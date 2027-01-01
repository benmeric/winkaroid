//! Hesap motoru: yazılan ifadeyi işlem önceliğiyle hesaplar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Angle {
    Deg,
    Rad,
}
struct P<'a> {
    s: &'a [char],
    i: usize,
    a: Angle,
    depth: u32,
}
/// Kapanmamış ayraçlar kendiliğinden kapanır, sondaki yarım işlem sayılmaz.
pub fn eval(s: &str, a: Angle) -> Option<f64> {
    let mut v: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    while v.last().is_some_and(|c| "+−×÷^(√".contains(*c)) || v.last().is_some_and(|c| c.is_alphabetic() && !matches!(c, 'π' | 'e')) {
        v.pop();
    }
    if v.is_empty() {
        return None;
    }
    let mut p = P { s: &v, i: 0, a, depth: 0 };
    let r = p.sum()?;
    (p.i == v.len() && r.is_finite()).then_some(r)
}
impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        let ok = self.peek() == Some(c);
        self.i += ok as usize;
        ok
    }
    fn sum(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 60 {
            return None;
        }
        let mut v = self.product()?;
        loop {
            let minus = match self.peek() {
                Some('+') => false,
                Some('−') => true,
                _ => break,
            };
            self.i += 1;
            let at = self.i;
            let mut r = self.product()?;
            // "200 + %10" cep hesap makinelerindeki gibi 220 eder.
            if self.s.get(self.i - 1) == Some(&'%') && self.s[at..self.i - 1].iter().all(|c| c.is_ascii_digit() || *c == '.') {
                r *= v;
            }
            v += if minus { -r } else { r };
        }
        self.depth -= 1;
        Some(v)
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some('×') => {
                    self.i += 1;
                    v *= self.unary()?;
                }
                Some('÷') => {
                    self.i += 1;
                    let d = self.unary()?;
                    if d == 0.0 {
                        return None;
                    }
                    v /= d;
                }
                // 2π, 3(4), 2√9
                Some(c) if c == '(' || c == '√' || c.is_alphabetic() => v *= self.unary()?,
                _ => return Some(v),
            }
        }
    }
    fn unary(&mut self) -> Option<f64> {
        let mut neg = false;
        while self.eat('−') {
            neg = !neg;
        }
        let v = self.power()?;
        Some(if neg { -v } else { v })
    }
    fn power(&mut self) -> Option<f64> {
        let mut v = self.atom()?;
        loop {
            if self.eat('%') {
                v /= 100.0;
            } else if self.eat('!') {
                if v < 0.0 || v > 170.0 || v.fract() != 0.0 {
                    return None;
                }
                v = (1..=v as u32).fold(1.0, |a, b| a * b as f64);
            } else if self.eat('²') {
                v *= v;
            } else if self.eat('³') {
                v = v * v * v;
            } else if self.eat('^') {
                v = v.powf(self.unary()?);
            } else {
                return Some(v);
            }
        }
    }
    fn atom(&mut self) -> Option<f64> {
        let c = self.peek()?;
        if c.is_ascii_digit() || c == '.' {
            let at = self.i;
            while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                self.i += 1;
            }
            // 1e-9 biçimindeki sonuçlar yeniden kullanılabilsin
            if self.peek() == Some('E') {
                self.i += 1;
                if matches!(self.peek(), Some('-' | '+')) {
                    self.i += 1;
                }
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.i += 1;
                }
            }
            return self.s[at..self.i].iter().collect::<String>().parse().ok();
        }
        self.i += 1;
        match c {
            '(' => {
                let v = self.sum()?;
                if self.peek().is_some() && !self.eat(')') {
                    return None;
                }
                Some(v)
            }
            '√' => {
                let v = self.unary()?;
                (v >= 0.0).then(|| v.sqrt())
            }
            'π' => Some(std::f64::consts::PI),
            _ if c.is_alphabetic() => {
                let mut w = c.to_string();
                while self.peek().is_some_and(|c| c.is_alphabetic() && c != 'π') {
                    w.push(self.s[self.i]);
                    self.i += 1;
                }
                if w == "e" {
                    return Some(std::f64::consts::E);
                }
                let v = self.atom()?;
                let to = if self.a == Angle::Deg { std::f64::consts::PI / 180.0 } else { 1.0 };
                // 180 derecenin sinüsü 0 çıksın, 1e-16 değil.
                let tidy = |v: f64| if v.abs() < 1e-15 { 0.0 } else { v };
                Some(match w.as_str() {
                    "sin" => tidy((v * to).sin()),
                    "cos" => tidy((v * to).cos()),
                    "tan" => {
                        if tidy((v * to).cos()) == 0.0 {
                            return None;
                        }
                        tidy((v * to).tan())
                    }
                    "asin" => v.asin() / to,
                    "acos" => v.acos() / to,
                    "atan" => v.atan() / to,
                    "ln" if v > 0.0 => v.ln(),
                    "log" if v > 0.0 => v.log10(),
                    "abs" => v.abs(),
                    _ => return None,
                })
            }
            _ => None,
        }
    }
}

/// Sonucu en çok 12 anlamlı basamakla yazar; ayraçlar ekranda eklenir.
pub fn plain(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let e = v.abs().log10().floor() as i32;
    if !(-9..15).contains(&e) {
        let s = format!("{v:.9e}");
        let (m, x) = s.split_once('e').unwrap();
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
        return format!("{m}E{x}").replacen('-', if v < 0.0 { "−" } else { "-" }, 1);
    }
    let s = format!("{:.*}", (11 - e).clamp(0, 15) as usize, v);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.replace('-', "−") }
}
/// Binlik ve ondalık ayraçlarını dile göre koyar.
pub fn pretty(s: &str, comma: bool) -> String {
    let (th, de) = if comma { ('.', ',') } else { (',', '.') };
    let mut out = String::new();
    let v: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < v.len() {
        if !v[i].is_ascii_digit() {
            out.push(if v[i] == '.' { de } else { v[i] });
            i += 1;
            continue;
        }
        let at = i;
        while i < v.len() && v[i].is_ascii_digit() {
            i += 1;
        }
        // Ondalık kısmın basamakları ayrılmaz.
        let whole = at == 0 || v[at - 1] != '.';
        for (k, c) in v[at..i].iter().enumerate() {
            if whole && k > 0 && (i - at - k) % 3 == 0 {
                out.push(th);
            }
            out.push(*c);
        }
    }
    out
}

/// Ölçü birimleri: (tr, en, kısaltma, temel birime çarpan)
pub type Unit = (&'static str, &'static str, &'static str, f64);
pub const KINDS: [(&str, &str, &[Unit]); 11] = [
    ("para", "currency", &[]),
    ("uzunluk", "length", &[("metre", "metres", "m", 1.0), ("kilometre", "kilometres", "km", 1000.0), ("santimetre", "centimetres", "cm", 0.01), ("milimetre", "millimetres", "mm", 0.001), ("mil", "miles", "mi", 1609.344), ("yarda", "yards", "yd", 0.9144), ("fit", "feet", "ft", 0.3048), ("inç", "inches", "in", 0.0254), ("deniz mili", "nautical miles", "nmi", 1852.0)]),
    ("ağırlık", "weight", &[("kilogram", "kilograms", "kg", 1.0), ("gram", "grams", "g", 0.001), ("miligram", "milligrams", "mg", 1e-6), ("ton", "tonnes", "t", 1000.0), ("libre", "pounds", "lb", 0.45359237), ("ons", "ounces", "oz", 0.028349523125), ("stone", "stones", "st", 6.35029318)]),
    ("sıcaklık", "temperature", &[("Santigrat", "Celsius", "°C", 1.0), ("Fahrenhayt", "Fahrenheit", "°F", 1.0), ("Kelvin", "Kelvin", "K", 1.0)]),
    ("alan", "area", &[("metrekare", "square metres", "m²", 1.0), ("kilometrekare", "square kilometres", "km²", 1e6), ("dönüm", "decares", "dönüm", 1000.0), ("hektar", "hectares", "ha", 1e4), ("santimetrekare", "square centimetres", "cm²", 1e-4), ("fit kare", "square feet", "ft²", 0.09290304), ("akre", "acres", "ac", 4046.8564224)]),
    ("hacim", "volume", &[("litre", "litres", "l", 1.0), ("mililitre", "millilitres", "ml", 0.001), ("metreküp", "cubic metres", "m³", 1000.0), ("yemek kaşığı", "tablespoons", "yk", 0.015), ("çay kaşığı", "teaspoons", "çk", 0.005), ("su bardağı (200 ml)", "cups (200 ml)", "sb", 0.2), ("galon (ABD)", "gallons (US)", "gal", 3.785411784), ("pint (ABD)", "pints (US)", "pt", 0.473176473)]),
    ("hız", "speed", &[("kilometre/saat", "kilometres/hour", "km/sa", 1.0 / 3.6), ("metre/saniye", "metres/second", "m/sn", 1.0), ("mil/saat", "miles/hour", "mph", 0.44704), ("knot", "knots", "kn", 0.514444444444)]),
    ("zaman", "time", &[("saniye", "seconds", "sn", 1.0), ("dakika", "minutes", "dk", 60.0), ("saat", "hours", "sa", 3600.0), ("gün", "days", "gün", 86400.0), ("hafta", "weeks", "hf", 604800.0), ("yıl (365 gün)", "years (365 days)", "yıl", 31_536_000.0)]),
    ("veri", "data", &[("megabayt", "megabytes", "MB", 1e6), ("gigabayt", "gigabytes", "GB", 1e9), ("terabayt", "terabytes", "TB", 1e12), ("kilobayt", "kilobytes", "kB", 1e3), ("bayt", "bytes", "B", 1.0), ("megabit", "megabits", "Mb", 125_000.0), ("gibibayt", "gibibytes", "GiB", 1_073_741_824.0)]),
    ("enerji", "energy", &[("kilokalori", "kilocalories", "kcal", 4184.0), ("jul", "joules", "J", 1.0), ("kilojul", "kilojoules", "kJ", 1000.0), ("kilovatsaat", "kilowatt hours", "kWh", 3.6e6)]),
    ("basınç", "pressure", &[("bar", "bars", "bar", 1e5), ("psi", "psi", "psi", 6894.757293168), ("atmosfer", "atmospheres", "atm", 101_325.0), ("hektopaskal", "hectopascals", "hPa", 100.0), ("milimetre cıva", "millimetres of mercury", "mmHg", 133.322387415)]),
];
pub fn convert(kind: usize, from: usize, to: usize, v: f64) -> f64 {
    let u = KINDS[kind].2;
    if KINDS[kind].1 == "temperature" {
        let c = match from {
            1 => (v - 32.0) / 1.8,
            2 => v - 273.15,
            _ => v,
        };
        return match to {
            1 => c * 1.8 + 32.0,
            2 => c + 273.15,
            _ => c,
        };
    }
    v * u[from].3 / u[to].3
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(s: &str) -> Option<String> {
        eval(s, Angle::Deg).map(plain)
    }
    #[test]
    fn sums() {
        for (s, want) in [
            ("2+3×4", "14"), ("(2+3)×4", "20"), ("10−4−3", "3"), ("2^3^2", "512"), ("−3²", "−9"), ("0.1+0.2", "0.3"), ("200+10%", "220"), ("200−10%", "180"), ("200×10%", "20"),
            ("50%", "0.5"), ("sin(30)", "0.5"), ("sin(180)", "0"), ("cos(60)", "0.5"), ("√9+1", "4"), ("√(9+16)", "5"), ("5!", "120"), ("2π", "6.28318530718"), ("2(3+4)", "14"), ("ln(e)", "1"),
            ("log(1000)", "3"), ("7+", "7"), ("(2+3", "5"), ("1÷3", "0.333333333333"), ("9×−2", "−18"), ("asin(1)", "90"), ("2E3+1", "2001"), ("100+50+10%", "165"), ("999999999999+1", "1000000000000"),
            ("5+(", "5"), ("3+sin(", "3"), ("10−(2+3)%", "9.95"),
        ] {
            assert_eq!(e(s).as_deref(), Some(want), "{s}");
        }
        for bad in ["", "1÷0", "√−4", "tan(90)", "1..2", "2)", "(−2)!", "171!", "ln(0)", "abc(2)", "10^400", ")"] {
            assert_eq!(e(bad), None, "{bad}");
        }
        assert_eq!(eval(&"(".repeat(500), Angle::Deg), None);
        assert_eq!(eval(&format!("{}1", "(".repeat(500)), Angle::Deg), None);
    }
    #[test]
    fn writing() {
        assert_eq!(pretty("1234567.8912+45", true), "1.234.567,8912+45");
        assert_eq!(pretty("−1234.5", false), "−1,234.5");
        assert_eq!((plain(1e20), plain(-2.5e-12), plain(123456789012345.0)), ("1E20".into(), "−2.5E-12".into(), "123456789012345".into()));
        // Yazılan sonuç yeniden hesaplanabilmeli
        for v in [1e20, 2.5e-12, 1234.5, 0.000123] {
            assert_eq!(eval(&plain(v), Angle::Rad), Some(v));
        }
    }
    #[test]
    fn units() {
        let u = |k: &str| KINDS.iter().position(|x| x.1 == k).unwrap();
        assert!((convert(u("length"), 4, 1, 1.0) - 1.609344).abs() < 1e-12);
        assert_eq!((convert(u("temperature"), 0, 1, 100.0), convert(u("temperature"), 1, 0, 32.0)), (212.0, 0.0));
        assert!((convert(u("weight"), 4, 0, 10.0) - 4.5359237).abs() < 1e-12);
    }
}
