//! Sıkıştırmasız, hizalı zip: sistem kütüphaneyi doğrudan eşleyebilir.
use sha2::Digest;

#[derive(Default)]
pub struct Zip {
    pub body: Vec<u8>,
    pub dir: Vec<u8>,
    pub n: u16,
    /// Eski tip (v1) imza için dosya özetleri
    pub files: Vec<(String, [u8; 32])>,
}

fn crc32(d: &[u8]) -> u32 {
    !d.iter().fold(!0u32, |mut c, b| {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 };
        }
        c
    })
}

impl Zip {
    pub fn add(&mut self, name: &str, data: &[u8], align: usize) {
        let at = self.body.len();
        let start = at + 30 + name.len();
        // Hizalama, Android'in tanıdığı 0xD935 ek alanıyla doldurulur.
        let mut pad = (align - (start + 6) % align) % align + 6;
        if start.is_multiple_of(align) {
            pad = 0;
        }
        let mut extra = vec![];
        if pad > 0 {
            extra.extend(0xD935u16.to_le_bytes());
            extra.extend(((pad - 4) as u16).to_le_bytes());
            extra.extend((align as u16).to_le_bytes());
            extra.resize(pad, 0);
        }
        // Sabit tarih (1980-01-01): aynı kaynak hep aynı apk'yı üretir.
        let mut common = vec![10, 0, 0, 0, 0, 0, 0, 0, 0x21, 0];
        common.extend(crc32(data).to_le_bytes());
        common.extend((data.len() as u32).to_le_bytes());
        common.extend((data.len() as u32).to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());

        self.body.extend(b"PK\x03\x04");
        self.body.extend(&common);
        self.body.extend((extra.len() as u16).to_le_bytes());
        self.body.extend(name.as_bytes());
        self.body.extend(&extra);
        assert_eq!(self.body.len() % align, 0);
        self.body.extend(data);

        self.dir.extend(b"PK\x01\x02\x0a\x00");
        self.dir.extend(&common);
        self.dir.extend([0; 12]);
        self.dir.extend((at as u32).to_le_bytes());
        self.dir.extend(name.as_bytes());
        self.n += 1;
        self.files.push((name.into(), sha2::Sha256::digest(data).into()));
    }

    pub fn end(&self, dir_at: usize) -> Vec<u8> {
        let mut e = b"PK\x05\x06\0\0\0\0".to_vec();
        e.extend(self.n.to_le_bytes());
        e.extend(self.n.to_le_bytes());
        e.extend((self.dir.len() as u32).to_le_bytes());
        e.extend((dir_at as u32).to_le_bytes());
        e.extend([0, 0]);
        e
    }
}
