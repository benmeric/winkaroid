//! Küçük bir JSON okuyucu: internetten gelen yanıtlar için.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}
static NULL: Json = Json::Null;
impl Json {
    pub fn parse(s: &str) -> Option<Json> {
        let mut p = P { s: s.as_bytes(), i: 0 };
        let v = p.value(0)?;
        p.space();
        (p.i == p.s.len()).then_some(v)
    }
    /// Alan; yoksa `Null`
    pub fn get(&self, k: &str) -> &Json {
        match self {
            Json::Map(m) => m.iter().find(|x| x.0 == k).map_or(&NULL, |x| &x.1),
            _ => &NULL,
        }
    }
    pub fn at(&self, i: usize) -> &Json {
        self.list().get(i).unwrap_or(&NULL)
    }
    pub fn list(&self) -> &[Json] {
        if let Json::List(v) = self { v } else { &[] }
    }
    pub fn num(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }
    pub fn text(&self) -> &str {
        if let Json::Text(s) = self { s } else { "" }
    }
}
struct P<'a> {
    s: &'a [u8],
    i: usize,
}
impl P<'_> {
    fn space(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let ok = self.s.get(self.i) == Some(&c);
        self.i += ok as usize;
        ok
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.s[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }
    fn value(&mut self, depth: u32) -> Option<Json> {
        if depth > 40 {
            return None;
        }
        self.space();
        match *self.s.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut m = vec![];
                if self.eat(b'}') {
                    return Some(Json::Map(m));
                }
                loop {
                    self.space();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    m.push((k, self.value(depth + 1)?));
                    if self.eat(b'}') {
                        return Some(Json::Map(m));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut v = vec![];
                if self.eat(b']') {
                    return Some(Json::List(v));
                }
                loop {
                    v.push(self.value(depth + 1)?);
                    if self.eat(b']') {
                        return Some(Json::List(v));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'"' => self.string().map(Json::Text),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            _ => {
                let at = self.i;
                while self.s.get(self.i).is_some_and(|c| b"+-.eE0123456789".contains(c)) {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[at..self.i]).ok()?.parse().ok().map(Json::Num)
            }
        }
    }
    fn hex(&mut self) -> Option<u32> {
        let h = self.s.get(self.i..self.i + 4)?;
        self.i += 4;
        u32::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        if self.s.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut v = vec![];
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(v).ok(),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let c = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' | b'f' => ' ',
                        b'u' => {
                            let mut u = self.hex()?;
                            if (0xD800..0xDC00).contains(&u) && self.s.get(self.i..self.i + 2) == Some(b"\\u") {
                                self.i += 2;
                                let w = self.hex()?;
                                u = 0x10000 + ((u - 0xD800) << 10) + w.checked_sub(0xDC00)?;
                            }
                            char::from_u32(u).unwrap_or('?')
                        }
                        e => e as char,
                    };
                    let mut b = [0; 4];
                    v.extend(c.encode_utf8(&mut b).as_bytes());
                }
                c => v.push(c),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads() {
        let j = Json::parse(r#" {"a":[1,-2.5e1,true,null],"b":{"c":"ş\u0131\n\ud83d\ude00\"/"}} "#).unwrap();
        assert_eq!((j.get("a").at(1).num(), j.get("a").at(9).num(), j.get("b").get("c").text()), (Some(-25.0), None, "şı\n😀\"/"));
        for bad in ["", "{", "[1,]", "{\"a\"}", "1 2", "\"\\u12", "tru", &"[".repeat(5000), "\"\\ud800\\u0041\""] {
            assert!(Json::parse(bad).is_none(), "{bad}");
        }
    }
}
