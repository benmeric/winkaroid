//! Saat uygulamasının kurduğu alarmlar. Hesap burada, çalma Android katmanındadır.
//! Her satır bir alarm: kimlik, açık, saat, dakika, günler (1: pazartesi … 64: pazar), tek seferlikse an (ms), ad, ses, titreşim, tür; sekmeyle ayrılır.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alarm {
    pub id: u32,
    pub on: bool,
    pub h: u8,
    pub m: u8,
    pub days: u8,
    /// Tek seferlik alarmın ya da geri sayımın anı
    pub at: i64,
    pub name: String,
    /// Ses adresi; boş: telefonun alarm sesi
    pub tone: String,
    pub buzz: bool,
    /// Geri sayım
    pub timer: bool,
}
/// Çalan alarm
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ring {
    pub name: String,
    pub tone: String,
    pub buzz: bool,
    pub timer: bool,
    /// Kurulduğu an (ms)
    pub at: i64,
}
impl Ring {
    pub fn write(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{}", self.at, self.tone, self.buzz as u8, self.timer as u8, self.name.replace(['\t', '\n'], " "))
    }
    pub fn read(s: &str) -> Option<Ring> {
        let p: Vec<&str> = s.trim_end_matches('\n').splitn(5, '\t').collect();
        let [at, tone, buzz, timer, name] = p[..] else { return None };
        Some(Ring { at: at.parse().ok()?, tone: tone.into(), buzz: buzz == "1", timer: timer == "1", name: name.into() })
    }
}

pub fn parse(s: &str) -> Vec<Alarm> {
    let one = |l: &str| {
        let p: Vec<&str> = l.split('\t').collect();
        if p.len() < 10 {
            return None;
        }
        Some(Alarm {
            id: p[0].parse().ok()?, on: p[1] == "1", h: p[2].parse().ok().filter(|h| *h < 24)?, m: p[3].parse().ok().filter(|m| *m < 60)?, days: p[4].parse::<u8>().ok()? & 127, at: p[5].parse().ok()?,
            name: p[6].chars().take(80).collect(), tone: p[7].into(), buzz: p[8] == "1", timer: p[9] == "1",
        })
    };
    s.lines().filter_map(one).take(64).collect()
}

/// Alarmın `now` anından sonraki ilk çalışı. `offset`: o anda yerel saatin UTC'den farkı (sn)
pub fn next(a: &Alarm, now: i64, offset: &dyn Fn(i64) -> i64) -> Option<i64> {
    if !a.on {
        return None;
    }
    if a.days == 0 {
        return (a.at > now).then_some(a.at);
    }
    let day0 = (now / 1000 + offset(now)).div_euclid(86_400);
    (day0..day0 + 9)
        .filter(|d| a.days >> (d + 3).rem_euclid(7) & 1 == 1)
        .map(|d| {
            let local = d * 86_400 + a.h as i64 * 3600 + a.m as i64 * 60;
            // Yaz saatine geçilen günde fark değişir: o anın farkı kullanılır.
            let guess = (local - offset(now)) * 1000;
            (local - offset(guess)) * 1000
        })
        .find(|t| *t > now)
}

/// Sıradaki an ve o anda çalacaklar
pub fn soonest(v: &[Alarm], now: i64, offset: &dyn Fn(i64) -> i64) -> Option<(i64, Ring)> {
    v.iter()
        .filter_map(|a| Some((next(a, now, offset)?, Ring { name: a.name.clone(), tone: a.tone.clone(), buzz: a.buzz, timer: a.timer, at: 0 })))
        .min_by_key(|x| x.0)
        .map(|(t, r)| (t, Ring { at: t, ..r }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_next() {
        // 2027-01-02 cumartesi 09:00 TR (06:00 UTC)
        let now = (20_820 * 86_400 + 6 * 3600) * 1000;
        let tr = |_: i64| 10_800;
        let a = |h, m, days, at| Alarm { id: 1, on: true, h, m, days, at, ..Default::default() };
        let day = |d: i64, h: i64, m: i64| ((20_820 + d) * 86_400 + h * 3600 + m * 60 - 10_800) * 1000;
        assert_eq!(next(&a(9, 30, 127, 0), now, &tr), Some(day(0, 9, 30)));
        assert_eq!(next(&a(9, 0, 127, 0), now, &tr), Some(day(1, 9, 0)));
        // Hafta içi: pazartesi
        assert_eq!(next(&a(7, 15, 0b1_1111, 0), now, &tr), Some(day(2, 7, 15)));
        assert_eq!(next(&a(8, 0, 1 << 5, 0), now, &tr), Some(day(7, 8, 0)));
        assert_eq!((next(&a(8, 0, 0, now - 5), now, &tr), next(&a(8, 0, 0, now + 5), now, &tr)), (None, Some(now + 5)));
        assert_eq!(next(&Alarm { on: false, ..a(9, 30, 127, 0) }, now, &tr), None);
        // Saat 1 ileri alınırken 08:00 yine yerel 08:00'dir.
        let change = now + 12 * 3_600_000;
        let eu = move |t: i64| if t >= change { 7200 } else { 3600 };
        let t = next(&a(6, 0, 127, 0), now, &eu).unwrap();
        assert_eq!((t / 1000 + 7200).rem_euclid(86_400), 6 * 3600);
    }
    #[test]
    fn reads_lines() {
        let s = "3\t1\t7\t5\t31\t0\tİş\tcontent://x\t1\t0\nbozuk\n4\t1\t25\t0\t0\t0\t\t\t0\t0\n";
        let v = parse(s);
        assert_eq!((v.len(), v[0].name.as_str(), v[0].tone.as_str(), v[0].days), (1, "İş", "content://x", 31));
        let r = Ring { name: "a".into(), tone: "b".into(), buzz: true, timer: false, at: 9 };
        assert_eq!(Ring::read(&r.write()), Some(r));
        assert_eq!(Ring::read("x"), None);
        assert_eq!(soonest(&v, 0, &|_| 0).unwrap().1.name, "İş");
    }
}
