//! Hesap makinesi: standart, bilimsel, programcı ve birim çevirici. Lumia'daki düz tuşlar, günümüzün geçmişi
//! ve anında sonucu.
mod calc;
use calc::*;
use karo_kit::wp::{self, Bar, Scroll, BAR};
use karo_kit::*;

const MODE: u32 = 10;
const DOTS: u32 = 20;
const HISTORY: u32 = 21;
const COPY: u32 = 22;
const CLEAR: u32 = 23;
const ANGLE: u32 = 24;
const BUZZ: u32 = 25;
const INV: u32 = 26;
const SWAP: u32 = 27;
const FROM: u32 = 28;
const TO: u32 = 29;
const BASE: u32 = 30;
const KIND: u32 = 50;
const KEY: u32 = 100;
const PAST: u32 = 300;
const CHOOSE: u32 = 500;

/// (ekranda, yazılan)
const SIMPLE: [&str; 20] = ["C", "( )", "%", "÷", "7", "8", "9", "×", "4", "5", "6", "−", "1", "2", "3", "+", "±", "0", ".", "="];
const MEM: [&str; 5] = ["MC", "MR", "M+", "M−", "⌫"];
const SCI: [&str; 10] = ["sin", "cos", "tan", "ln", "log", "√", "x²", "xʸ", "n!", "π"];
const SCI_INV: [&str; 10] = ["asin", "acos", "atan", "eˣ", "10ˣ", "x³", "1/x", "|x|", "E", "e"];
const PROG: [&str; 28] = [
    "A", "B", "C", "D", "E", "F", "⌫", "AND", "OR", "XOR", "NOT", "<<", ">>", "AC", "7", "8", "9", "÷", "4", "5", "6", "×", "1", "2", "3", "−", "0", "=",
];

struct Hesap {
    mode: usize,
    text: String,
    /// Son basılan "=": yeni rakam baştan başlar
    done: bool,
    bad: bool,
    past: Vec<(String, String)>,
    show_past: bool,
    mem: f64,
    angle: Angle,
    inv: bool,
    buzz: bool,
    bar: Bar,
    scroll: Scroll,
    // Programcı
    base: u32,
    num: i64,
    held: Option<(String, i64)>,
    fresh: bool,
    // Çevirici
    kind: usize,
    unit: [usize; 2],
    money: [String; 2],
    amount: String,
    pick: Option<usize>,
}

impl Hesap {
    fn save(&self) {
        let p: Vec<String> = self.past.iter().map(|p| format!("{}\t{}", p.0, p.1)).collect();
        store("gecmis", &p.join("\n"));
        store("ayar", &format!("{} {} {} {} {} {} {} {} {}", self.mode, (self.angle == Angle::Rad) as u8, self.buzz as u8, self.kind, self.unit[0], self.unit[1], self.money[0], self.money[1], self.mem));
    }
    fn comma(&self) -> bool {
        lang("t", "e") == "t"
    }
    fn result(&self) -> Option<String> {
        eval(&self.text, self.angle).map(plain)
    }
    fn digit(&mut self, c: &str) {
        if self.done {
            self.text.clear();
        }
        self.done = false;
        let tail: String = self.text.chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if c == "." {
            if tail.contains('.') {
                return;
            }
            if tail.is_empty() {
                self.text.push('0');
            }
        } else if tail == "0" {
            self.text.pop();
        }
        if tail.len() < 16 && self.text.chars().count() < 120 {
            self.text += c;
        }
    }
    fn op(&mut self, c: char) {
        self.done = false;
        if self.text.is_empty() {
            if c != '−' {
                return;
            }
        } else if c == '−' && self.text.ends_with(['×', '÷', '^', '(']) {
            // Eksi sayı yazılabilir.
        } else {
            while self.text.ends_with(['+', '−', '×', '÷', '^']) {
                self.text.pop();
            }
            if self.text.ends_with('(') || self.text.is_empty() {
                return;
            }
        }
        self.text.push(c);
    }
    /// İşlev ya da sabit ekler; az önce sonuç çıktıysa baştan başlar.
    fn word(&mut self, w: &str) {
        if self.done {
            self.text.clear();
        }
        self.done = false;
        self.text += w;
    }
    fn press(&mut self, k: &str) {
        self.bad = false;
        match k {
            "C" => self.text.clear(),
            "⌫" => {
                self.done = false;
                // İşlev adı bir bütün silinir: "sin(" gibi
                let had = self.text.pop();
                if had == Some('(') {
                    while self.text.ends_with(|c: char| c.is_ascii_lowercase()) {
                        self.text.pop();
                    }
                }
            }
            "=" => match self.result() {
                Some(r) => {
                    if r != self.text {
                        self.past.insert(0, (std::mem::take(&mut self.text), r.clone()));
                        self.past.truncate(60);
                        self.save();
                    }
                    (self.text, self.done) = (r, true);
                }
                None => self.bad = !self.text.is_empty(),
            },
            "+" | "−" | "×" | "÷" => self.op(k.chars().next().unwrap()),
            "xʸ" => self.op('^'),
            "%" | "x²" | "x³" | "n!" => {
                if self.text.ends_with(|c: char| c.is_ascii_digit() || ")%²³!πe".contains(c)) {
                    self.done = false;
                    self.text += match k { "x²" => "²", "x³" => "³", "n!" => "!", _ => "%" };
                }
            }
            "( )" => {
                self.done = false;
                let open = self.text.matches('(').count() > self.text.matches(')').count();
                let after = self.text.ends_with(|c: char| c.is_ascii_digit() || ")%²³!πe".contains(c));
                self.text.push(if open && after { ')' } else { '(' });
            }
            "±" => {
                self.done = false;
                // Son sayının işaretini çevirir.
                let n = self.text.chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').count();
                let v: Vec<char> = self.text.chars().collect();
                let at = v.len() - n;
                let (head, tail): (String, String) = (v[..at].iter().collect(), v[at..].iter().collect());
                self.text = if let Some(h) = head.strip_suffix("(−") {
                    format!("{h}{tail}")
                } else if head == "−" {
                    tail
                } else if head.is_empty() {
                    format!("−{tail}")
                } else {
                    format!("{head}(−{tail}")
                };
            }
            "1/x" => self.text = if self.text.is_empty() { String::new() } else { format!("1÷({})", self.text) },
            "|x|" => self.word("abs("),
            "eˣ" => self.word("e^"),
            "10ˣ" => self.word("10^"),
            "√" => self.word("√"),
            "π" | "e" => self.word(k),
            "E" => {
                if self.text.ends_with(|c: char| c.is_ascii_digit()) {
                    self.text += "×10^";
                }
            }
            "MC" => self.mem = 0.0,
            "MR" => {
                let m = plain(self.mem);
                if self.text.ends_with(|c: char| c.is_ascii_digit() || c == '.') {
                    self.text.clear();
                }
                self.word(&m);
            }
            "M+" | "M−" => {
                if let Some(v) = eval(&self.text, self.angle) {
                    self.mem += if k == "M+" { v } else { -v };
                    self.done = true;
                    self.save();
                }
            }
            _ if k.len() == 1 => self.digit(k),
            _ => self.word(&format!("{k}(")),
        }
    }

    // ---- programcı -------------------------------------------------------------

    fn radix(&self) -> u32 {
        [16, 10, 8, 2][self.base as usize]
    }
    fn write(v: i64, r: u32) -> String {
        match r {
            10 => v.to_string().replace('-', "−"),
            16 => format!("{v:X}"),
            8 => format!("{v:o}"),
            _ => format!("{v:b}"),
        }
    }
    fn settle(&mut self) {
        if let Some((op, a)) = self.held.take() {
            let b = self.num;
            self.num = match op.as_str() {
                "+" => a.wrapping_add(b),
                "−" => a.wrapping_sub(b),
                "×" => a.wrapping_mul(b),
                "÷" if b == 0 => {
                    self.bad = true;
                    0
                }
                "÷" => a.wrapping_div(b),
                "AND" => a & b,
                "OR" => a | b,
                "XOR" => a ^ b,
                "<<" => a.wrapping_shl(b as u32 & 63),
                _ => a.wrapping_shr(b as u32 & 63),
            };
        }
    }
    fn code(&mut self, k: &str) {
        self.bad = false;
        match k {
            "AC" => (self.num, self.held) = (0, None),
            "⌫" => self.num /= self.radix() as i64,
            "NOT" => self.num = !self.num,
            "=" => {
                self.settle();
                self.fresh = true;
            }
            _ if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => {
                let d = k.chars().next().and_then(|c| c.to_digit(16)).unwrap_or(0);
                if d < self.radix() {
                    let old = if std::mem::take(&mut self.fresh) { 0 } else { self.num };
                    if let Some(v) = old.checked_mul(self.radix() as i64).and_then(|v| v.checked_add(d as i64)) {
                        self.num = v;
                    }
                }
            }
            op => {
                if !self.fresh {
                    self.settle();
                }
                (self.held, self.fresh) = (Some((op.to_string(), self.num)), true);
            }
        }
    }

    // ---- çizim -------------------------------------------------------------------

    /// Düz Lumia tuşu: rakamlar açık, işlemler koyu, eşittir vurgu renginde
    fn key(&self, ui: &mut Ui, r: Rect, s: &str, id: u32, z: f32) {
        let down = ui.hit(r, id);
        let digit = s.len() == 1 && (s.as_bytes()[0].is_ascii_digit() || s == ".");
        let c = match s {
            _ if down => ui.accent,
            "=" => ui.accent,
            _ if digit || s == "±" => if ui.dark { rgb(0x3a3a3a) } else { rgb(0xd6d6d6) },
            _ => if ui.dark { rgb(0x222222) } else { rgb(0xe8e8e8) },
        };
        ui.fill(r, c);
        let ink = if s == "=" || down { WHITE } else { ui.fg };
        if s == "⌫" {
            return ui.icon("backspace", r.cx(), r.cy(), z * 0.95, ink);
        }
        let t = match s {
            "." if self.comma() => ",",
            s => s,
        };
        // Yazı tipinde olmayan üst simgeler küçük yazıyla kurulur.
        let (a, b) = match t {
            "xʸ" => ("x", "y"),
            "eˣ" => ("e", "x"),
            "10ˣ" => ("10", "x"),
            _ => (t, ""),
        };
        let (w, v) = (ui.measure(a, z, false), if b.is_empty() { 0.0 } else { ui.measure(b, z * 0.62, false) });
        let x = r.cx() - (w + v) / 2.0;
        ui.text(a, x, r.cy() + z * 0.35, z, false, ink, r.w);
        if !b.is_empty() {
            ui.text(b, x + w, r.cy() - z * 0.08, z * 0.62, false, ink, r.w);
        }
    }
    fn grid(&self, ui: &mut Ui, r: Rect, keys: &[&str], cols: usize, id: u32, z: f32) {
        let g = 4.0;
        let rows = keys.len().div_ceil(cols);
        let (w, h) = ((r.w - g * (cols - 1) as f32) / cols as f32, (r.h - g * (rows - 1) as f32) / rows as f32);
        for (i, k) in keys.iter().enumerate() {
            self.key(ui, Rect::new(r.x + (i % cols) as f32 * (w + g), r.y + (i / cols) as f32 * (h + g), w, h), k, id + i as u32, z.min(h * 0.55));
        }
    }
    fn right(&self, ui: &mut Ui, s: &str, y: f32, mut z: f32, c: Color) {
        let max = ui.w - 36.0;
        while z > 20.0 && ui.measure(s, z, false) > max {
            z -= 2.0;
        }
        // Sığmayanın sonu görünür.
        let mut t = s.to_string();
        while ui.measure(&t, z, false) > max && t.chars().count() > 4 {
            t = format!("…{}", t.chars().skip(3).collect::<String>());
        }
        let w = ui.measure(&t, z, false);
        ui.text(&t, ui.w - 18.0 - w, y, z, false, c, max + 4.0);
    }
    fn display(&mut self, ui: &mut Ui, r: Rect) {
        if self.mem != 0.0 {
            ui.text(&format!("M  {}", pretty(&plain(self.mem), self.comma())), 19.0, r.y + 18.0, 14.0, true, ui.accent, ui.w * 0.5);
        }
        if self.mode == 1 {
            let s = if self.angle == Angle::Deg { lang("DERECE", "DEGREES") } else { lang("RADYAN", "RADIANS") };
            let w = ui.measure(s, 13.0, true);
            ui.text(s, ui.w - 18.0 - w, r.y + 18.0, 13.0, true, ui.accent, 120.0);
            ui.hit(Rect::new(ui.w - 120.0, r.y, 120.0, 34.0), ANGLE);
        }
        let low = r.y + r.h;
        if self.bad {
            self.right(ui, lang("hesaplanamıyor", "cannot calculate"), low - 16.0, 26.0, rgb(0xe05a4a));
        } else if self.done {
            if let Some(p) = self.past.first().filter(|p| p.1 == self.text) {
                self.right(ui, &format!("{} =", pretty(&p.0, self.comma())), low - 84.0, 22.0, ui.dim);
            }
        } else if let Some(v) = self.result().filter(|v| *v != self.text) {
            self.right(ui, &format!("= {}", pretty(&v, self.comma())), low - 14.0, 26.0, ui.dim);
        }
        let s = if self.text.is_empty() { "0".into() } else { pretty(&self.text, self.comma()) };
        self.right(ui, &s, if self.done { low - 20.0 } else { low - 50.0 }, if self.done { 68.0 } else { 60.0 }, ui.fg);
    }
    fn past_list(&mut self, ui: &mut Ui, r: Rect) {
        ui.clip(r);
        let y0 = r.y - self.scroll.step();
        let past = std::mem::take(&mut self.past);
        for (i, (a, b)) in past.iter().enumerate() {
            let q = Rect::new(0.0, y0 + i as f32 * 84.0, ui.w, 84.0);
            if q.y > r.y + r.h || q.y + q.h < r.y {
                continue;
            }
            if ui.hit(q, PAST + i as u32) {
                ui.fill(q, fade(ui.fg, 0.12));
            }
            self.right(ui, &format!("{} =", pretty(a, self.comma())), q.y + 28.0, 18.0, ui.dim);
            self.right(ui, &pretty(b, self.comma()), q.y + 64.0, 34.0, ui.fg);
        }
        if past.is_empty() {
            ui.text(lang("Henüz hesap yapmadın.", "No calculations yet."), 19.0, r.y + 30.0, 18.0, false, ui.dim, ui.w);
        }
        self.scroll.max = (past.len() as f32 * 84.0 - r.h).max(0.0);
        self.past = past;
        ui.unclip();
    }
    fn programmer(&mut self, ui: &mut Ui, r: Rect) {
        for (i, name) in ["HEX", "DEC", "OCT", "BIN"].iter().enumerate() {
            let q = Rect::new(0.0, r.y + i as f32 * 44.0, ui.w, 44.0);
            let on = self.base as usize == i;
            ui.hit(q, BASE + i as u32);
            if on {
                ui.fill(Rect::new(0.0, q.y + 6.0, 5.0, 32.0), ui.accent);
            }
            ui.text(name, 19.0, q.y + 29.0, 15.0, true, if on { ui.accent } else { ui.dim }, 60.0);
            let s = Self::write(self.num, [16, 10, 8, 2][i]);
            let s = if s.len() > 20 && i == 3 { format!("…{}", &s[s.len() - 32.min(s.len())..]) } else { s };
            let mut z = if on { 30.0 } else { 19.0 };
            while z > 11.0 && ui.measure(&s, z, false) > ui.w - 100.0 {
                z -= 1.0;
            }
            let w = ui.measure(&s, z, false);
            ui.text(&s, ui.w - 18.0 - w, q.y + 31.0, z, false, if on { ui.fg } else { ui.dim }, ui.w);
        }
        let note = if self.bad { lang("sıfıra bölünmez", "cannot divide by zero").to_string() } else { self.held.as_ref().map_or(String::new(), |h| format!("{} {}", Self::write(h.1, self.radix()), h.0)) };
        ui.text(&note, 19.0, r.y + 196.0, 15.0, false, ui.accent, ui.w - 40.0);
        let y = r.y + 206.0;
        self.grid(ui, Rect::new(8.0, y, ui.w - 16.0, (r.h - 206.0) * 0.36), &PROG[..14], 7, KEY, 19.0);
        let y2 = y + (r.h - 206.0) * 0.36 + 4.0;
        self.grid(ui, Rect::new(8.0, y2, ui.w - 16.0, r.y + r.h - y2), &PROG_LOW, 4, KEY + 20, 28.0);
    }
    fn units(&self) -> Vec<(String, String)> {
        if self.kind > 0 {
            return KINDS[self.kind].2.iter().map(|u| (lang(u.0, u.1).to_string(), u.2.to_string())).collect();
        }
        rates().map_or(vec![], |r| r.1.into_iter().map(|(k, _)| (money_name(&k).map_or(k.clone(), |n| format!("{n} ({k})")), k)).collect())
    }
    fn chosen(&self, side: usize, units: &[(String, String)]) -> usize {
        let i = if self.kind == 0 { units.iter().position(|u| u.1 == self.money[side]).unwrap_or(side) } else { self.unit[side] };
        i.min(units.len().saturating_sub(1))
    }
    fn converter(&mut self, ui: &mut Ui, r: Rect) {
        let units = self.units();
        // Ölçü türleri: yana sıralı düğmeler
        let mut y = r.y;
        let (mut x, m) = (19.0, 19.0);
        for (i, k) in KINDS.iter().enumerate() {
            let s = lang(k.0, k.1);
            let w = ui.measure(s, 17.0, false) + 14.0;
            if x + w > ui.w - 8.0 {
                (x, y) = (m, y + 32.0);
            }
            ui.hit(Rect::new(x - 6.0, y, w + 4.0, 32.0), KIND + i as u32);
            ui.text(s, x, y + 22.0, 17.0, i == self.kind, if i == self.kind { ui.accent } else { ui.dim }, w);
            x += w;
        }
        y += 42.0;
        if units.is_empty() {
            ui.para(lang("Kurlar alınıyor. İnternet yoksa diğer ölçüler çalışmaya devam eder.", "Getting the rates. Other units work without internet."), m, y + 24.0, 17.0, ui.dim, ui.w - 40.0, 3);
            wake(1.0);
            return;
        }
        let (a, b) = (self.chosen(0, &units), self.chosen(1, &units));
        let v: f64 = self.amount.parse().unwrap_or(0.0);
        let out = if self.kind == 0 {
            let all = rates().map(|r| r.1).unwrap_or_default();
            v / all[a].1 * all[b].1
        } else {
            convert(self.kind, a, b, v)
        };
        let out = if self.kind == 0 { plain((out * 100.0).round() / 100.0) } else { plain(out) };
        let keys = (r.h * 0.44).min(300.0);
        let room = (r.y + r.h - keys - y - 10.0) / 2.0;
        for (side, (s, u)) in [(pretty(if self.amount.is_empty() { "0" } else { &self.amount }, self.comma()), a), (pretty(&out, self.comma()), b)].into_iter().enumerate() {
            let q = Rect::new(0.0, y + side as f32 * room, ui.w, room);
            let mut z = (room * 0.5).min(50.0);
            while z > 20.0 && ui.measure(&s, z, false) > ui.w - 110.0 {
                z -= 2.0;
            }
            ui.text(&s, m, q.y + room * 0.48, z, false, if side == 0 { ui.fg } else { ui.accent }, ui.w - 100.0);
            let down = ui.hit(Rect::new(0.0, q.y + room * 0.54, ui.w - 70.0, room * 0.42), [FROM, TO][side]);
            let w = ui.text(&units[u].0, m, q.y + room * 0.80, 19.0, false, if down { ui.accent } else { ui.fg }, ui.w - 130.0);
            ui.icon("keyboard_arrow_down", m + w + 16.0, q.y + room * 0.80 - 6.0, 22.0, ui.dim);
        }
        wp::round(ui, ui.w - 42.0, y + room, "swap_vert", SWAP, true);
        if self.kind == 0 {
            if let Some((d, _)) = rates() {
                ui.text(&format!("{} {d}", lang("Kur tarihi", "Rates of")), m, r.y + r.h - keys - 4.0, 13.0, false, ui.dim, ui.w);
            }
        }
        self.grid(ui, Rect::new(8.0, r.y + r.h - keys + 4.0, ui.w - 16.0, keys - 4.0), &["7", "8", "9", "4", "5", "6", "1", "2", "3", ".", "0", "⌫"], 3, KEY, 28.0);
    }
    fn chooser(&mut self, ui: &mut Ui, side: usize) {
        let units = self.units();
        let y = ui.top + wp::title(ui, lang("HESAP MAKİNESİ", "CALCULATOR"), if side == 0 { lang("neyden", "from") } else { lang("neye", "to") }, ui.top);
        let r = Rect::new(0.0, y, ui.w, ui.h - ui.bottom - y);
        ui.clip(r);
        let y0 = y - self.scroll.step();
        let sel = self.chosen(side, &units);
        for (i, u) in units.iter().enumerate() {
            let q = Rect::new(0.0, y0 + i as f32 * 54.0, ui.w, 54.0);
            if q.y > r.y + r.h || q.y + q.h < r.y {
                continue;
            }
            ui.hit(q, CHOOSE + i as u32);
            ui.text(&u.0, 19.0, q.y + 36.0, 24.0, false, if i == sel { ui.accent } else { ui.fg }, ui.w - 40.0);
        }
        self.scroll.max = (units.len() as f32 * 54.0 - r.h).max(0.0);
        ui.unclip();
    }
}
const PROG_LOW: [&str; 16] = ["7", "8", "9", "÷", "4", "5", "6", "×", "1", "2", "3", "−", "0", "DEL", "+", "="];
fn money_name(k: &str) -> Option<&'static str> {
    Some(match k {
        "TRY" => lang("Türk lirası", "Turkish lira"),
        "EUR" => lang("Avro", "Euro"),
        "USD" => lang("ABD doları", "US dollar"),
        "GBP" => lang("İngiliz sterlini", "British pound"),
        "CHF" => lang("İsviçre frangı", "Swiss franc"),
        "JPY" => lang("Japon yeni", "Japanese yen"),
        "CNY" => lang("Çin yuanı", "Chinese yuan"),
        "CAD" => lang("Kanada doları", "Canadian dollar"),
        "AUD" => lang("Avustralya doları", "Australian dollar"),
        "SEK" => lang("İsveç kronu", "Swedish krona"),
        "NOK" => lang("Norveç kronu", "Norwegian krone"),
        "DKK" => lang("Danimarka kronu", "Danish krone"),
        "PLN" => lang("Polonya zlotisi", "Polish zloty"),
        "INR" => lang("Hindistan rupisi", "Indian rupee"),
        "KRW" => lang("Güney Kore wonu", "South Korean won"),
        _ => return None,
    })
}

impl App for Hesap {
    fn new() -> Hesap {
        let a = load("ayar").unwrap_or_default();
        let v: Vec<&str> = a.split(' ').collect();
        let n = |i: usize, or: usize| v.get(i).and_then(|x| x.parse::<usize>().ok()).unwrap_or(or);
        let w = |i: usize, or: &str| v.get(i).filter(|x| x.len() == 3).unwrap_or(&or).to_string();
        let past = load("gecmis").unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect();
        Hesap {
            mode: n(0, 0).min(3), text: String::new(), done: false, bad: false, past, show_past: false, mem: v.get(8).and_then(|x| x.parse().ok()).unwrap_or(0.0),
            angle: if n(1, 0) > 0 { Angle::Rad } else { Angle::Deg }, inv: false, buzz: n(2, 1) > 0, bar: Bar::default(), scroll: Scroll::default(),
            base: 1, num: 0, held: None, fresh: false, kind: n(3, 1).min(KINDS.len() - 1), unit: [n(4, 0), n(5, 1)], money: [w(6, "USD"), w(7, "TRY")], amount: "1".into(), pick: None,
        }
    }
    fn draw(&mut self, ui: &mut Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), ui.bg);
        if let Some(side) = self.pick {
            return self.chooser(ui, side);
        }
        let app = lang("HESAP MAKİNESİ", "CALCULATOR");
        let low = ui.h - ui.bottom - BAR;
        let names = [lang("standart", "standard"), lang("bilimsel", "scientific"), lang("programcı", "programmer"), lang("çevirici", "converter")];
        let y = ui.top + if self.show_past { wp::title(ui, app, lang("geçmiş", "history"), ui.top) } else { wp::pivot(ui, app, &names, self.mode, ui.top, MODE) };
        let r = Rect::new(0.0, y, ui.w, low - y - 6.0);
        if self.show_past {
            self.past_list(ui, r);
        } else {
            match self.mode {
                2 => self.programmer(ui, r),
                3 => self.converter(ui, r),
                m => {
                    let shown = if m == 0 { r.h * 0.27 } else { r.h * 0.22 };
                    self.display(ui, Rect::new(0.0, r.y, ui.w, shown));
                    let mut y = r.y + shown;
                    let small = 40.0;
                    self.grid(ui, Rect::new(8.0, y, ui.w - 16.0, small), &MEM, 5, KEY, 17.0);
                    y += small + 4.0;
                    if m == 1 {
                        let h = 44.0;
                        let q = Rect::new(8.0, y, ui.w - 16.0, h);
                        // İlk sıra: ters düğmesi ve açı birimi
                        let on = ui.hit(Rect::new(q.x, q.y, 64.0, h), INV) || self.inv;
                        ui.fill(Rect::new(q.x, q.y, 64.0, h * 2.0 + 4.0), if on { ui.accent } else if ui.dark { rgb(0x222222) } else { rgb(0xe8e8e8) });
                        ui.hit(Rect::new(q.x, q.y, 64.0, h * 2.0 + 4.0), INV);
                        ui.center(lang("2.", "2nd"), q.x + 32.0, q.y + h + 8.0, 19.0, false, if on { WHITE } else { ui.fg }, 60.0);
                        let keys = if self.inv { SCI_INV } else { SCI };
                        self.grid(ui, Rect::new(q.x + 68.0, y, q.w - 68.0, h * 2.0 + 4.0), &keys, 5, KEY + 10, 18.0);
                        y += h * 2.0 + 8.0;
                    }
                    self.grid(ui, Rect::new(8.0, y, ui.w - 16.0, r.y + r.h - y), &SIMPLE, 4, KEY + 20, 32.0);
                }
            }
        }
        let yes = |b: bool| if b { lang("açık", "on") } else { lang("kapalı", "off") };
        let angle = if self.angle == Angle::Deg { lang("derece", "degrees") } else { lang("radyan", "radians") };
        let rows = [(lang("açı birimi", "angle unit"), angle, ANGLE), (lang("tuş titreşimi", "key vibration"), yes(self.buzz), BUZZ), (lang("geçmişi temizle", "clear history"), "", CLEAR)];
        let low = self.bar.draw(ui, &rows, DOTS);
        let cy = low + BAR / 2.0;
        wp::round(ui, ui.w / 2.0 - 34.0, cy, if self.show_past { "calculate" } else { "history" }, HISTORY, true);
        wp::round(ui, ui.w / 2.0 + 34.0, cy, "content_copy", COPY, self.mode < 2 || self.show_past || self.mode == 2);
    }
    fn touch(&mut self, k: Touch, _: f32, _: f32, _: f32, dy: f32) {
        if !self.bar.touch(k, dy) && (self.show_past || self.pick.is_some()) {
            self.scroll.touch(k, dy);
        }
    }
    fn tap(&mut self, id: u32) {
        if id >= KEY && id < PAST && self.buzz {
            haptic();
        }
        if !(KEY..PAST).contains(&id) && !matches!(id, DOTS | 0) {
            self.bar.close();
        }
        match id {
            0 => {}
            CHOOSE.. => {
                if let (Some(side), Some(u)) = (self.pick.take(), self.units().get((id - CHOOSE) as usize)) {
                    if self.kind == 0 { self.money[side] = u.1.clone() } else { self.unit[side] = (id - CHOOSE) as usize }
                    self.save();
                }
            }
            PAST.. => {
                if let Some(p) = self.past.get((id - PAST) as usize) {
                    (self.text, self.done, self.show_past) = (p.1.clone(), true, false);
                    self.mode = self.mode.min(1);
                }
            }
            KEY.. => {
                let i = (id - KEY) as usize;
                match self.mode {
                    2 => {
                        let k = if i >= 20 { PROG_LOW[i - 20] } else { PROG[i] };
                        self.code(if k == "DEL" { "⌫" } else { k });
                    }
                    3 => match ["7", "8", "9", "4", "5", "6", "1", "2", "3", ".", "0", "⌫"][i.min(11)] {
                        "⌫" => {
                            self.amount.pop();
                        }
                        "." if self.amount.contains('.') => {}
                        k if self.amount.len() < 14 => {
                            if self.amount == "0" && k != "." {
                                self.amount.clear();
                            }
                            self.amount += k;
                        }
                        _ => {}
                    },
                    _ => {
                        let k = match i {
                            0..=4 => MEM[i],
                            10..=19 if self.inv => SCI_INV[i - 10],
                            10..=19 => SCI[i - 10],
                            _ => SIMPLE[(i - 20).min(19)],
                        };
                        self.press(k);
                    }
                }
            }
            KIND.. => {
                let k = (id - KIND) as usize;
                if k != self.kind {
                    (self.kind, self.unit) = (k, [0, 1]);
                    self.save();
                }
            }
            BASE.. => self.base = id - BASE,
            FROM | TO => {
                self.pick = Some((id == TO) as usize);
                self.scroll.top();
            }
            SWAP => {
                self.unit.swap(0, 1);
                self.money.swap(0, 1);
                self.save();
            }
            INV => self.inv = !self.inv,
            BUZZ => {
                self.buzz = !self.buzz;
                self.save();
            }
            ANGLE => {
                self.angle = if self.angle == Angle::Deg { Angle::Rad } else { Angle::Deg };
                self.save();
            }
            CLEAR => {
                self.past.clear();
                self.save();
            }
            COPY => {
                let s = match self.mode {
                    2 => Self::write(self.num, self.radix()),
                    _ => self.result().unwrap_or_default(),
                };
                if !s.is_empty() {
                    copy(&s.replace('−', "-").replace('.', if self.comma() { "," } else { "." }));
                }
            }
            HISTORY => {
                self.show_past = !self.show_past;
                self.scroll.top();
            }
            DOTS => self.bar.open = !self.bar.open,
            MODE.. => {
                self.mode = ((id - MODE) as usize).min(3);
                self.save();
            }
            _ => {}
        }
    }
    fn back(&mut self) -> bool {
        self.bar.close() || self.pick.take().is_some() || std::mem::take(&mut self.show_past)
    }
}

karo_kit::app!(Hesap);
