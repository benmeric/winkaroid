//! APK imzası: v1 (JAR) + v2, ECDSA P-256. Anahtar `anahtar/` klasöründe saklanır:
//! güncellemelerin eski sürümün üstüne kurulabilmesi için aynı anahtar gerekir.
use crate::zip::Zip;
use p256::ecdsa::{signature::Signer, DerSignature, SigningKey};
use p256::pkcs8::EncodePublicKey;
use sha2::{Digest, Sha256};
use std::path::Path;

fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut v = vec![tag];
    match body.len() {
        n if n < 128 => v.push(n as u8),
        n if n < 256 => v.extend([0x81, n as u8]),
        n => v.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    v.extend(body);
    v
}

fn certificate(k: &SigningKey, spki: &[u8]) -> Vec<u8> {
    let alg = der(0x30, &[&[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2]]); // ecdsa-with-SHA256
    let cn = der(0x30, &[&[0x06, 3, 0x55, 4, 3], &der(0x0c, &[b"Karo Launcher"])]);
    let name = der(0x30, &[&der(0x31, &[&cn])]);
    let valid = der(0x30, &[&der(0x17, &[b"260101000000Z"]), &der(0x18, &[b"20610101000000Z"])]);
    let tbs = der(0x30, &[&[0xa0, 3, 2, 1, 2], &[2, 1, 1], &alg, &name, &valid, &name, spki]);
    let sig: DerSignature = k.sign(&tbs);
    der(0x30, &[&tbs, &alg, &der(0x03, &[&[0], sig.as_bytes()])])
}

fn identity(dir: &Path) -> (SigningKey, Vec<u8>, Vec<u8>) {
    let (kf, cf) = (dir.join("karo.key"), dir.join("karo.cer"));
    let raw = std::fs::read(&kf).unwrap_or_else(|_| {
        let mut b = [0u8; 32];
        getrandom::getrandom(&mut b).expect("rastgele sayı");
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(&kf, b).unwrap();
        let _ = std::fs::remove_file(&cf);
        b.to_vec()
    });
    let k = SigningKey::from_slice(&raw).expect("anahtar/karo.key bozuk");
    let spki = k.verifying_key().to_public_key_der().unwrap().as_bytes().to_vec();
    let cert = std::fs::read(&cf).unwrap_or_else(|_| {
        let c = certificate(&k, &spki);
        std::fs::write(&cf, &c).unwrap();
        c
    });
    (k, cert, spki)
}

fn pre(d: &[u8]) -> Vec<u8> {
    [&(d.len() as u32).to_le_bytes(), d].concat()
}

fn b64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    d.chunks(3)
        .flat_map(|c| {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            (0..4).map(move |i| if i > c.len() { '=' } else { T[(n >> (18 - 6 * i) & 63) as usize] as char })
        })
        .collect()
}

/// META-INF altındaki eski tip imza; bazı üretici kurulum ekranları hâlâ bunu okur.
fn v1(z: &mut Zip, key: &SigningKey, cert: &[u8]) {
    let head = "Manifest-Version: 1.0\r\nCreated-By: Karo\r\n\r\n";
    let (mut mf, mut parts) = (head.to_string(), String::new());
    for (name, d) in &z.files {
        let s = format!("Name: {name}\r\nSHA-256-Digest: {}\r\n\r\n", b64(d));
        parts += &format!("Name: {name}\r\nSHA-256-Digest: {}\r\n\r\n", b64(&Sha256::digest(&s)));
        mf += &s;
    }
    let sf = format!(
        "Signature-Version: 1.0\r\nCreated-By: Karo\r\nSHA-256-Digest-Manifest: {}\r\nX-Android-APK-Signed: 2\r\n\r\n{parts}",
        b64(&Sha256::digest(&mf))
    );
    let sig: DerSignature = key.sign(sf.as_bytes());
    let sha = der(0x30, &[&[0x06, 9, 0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 1], &[5, 0]]);
    let ec = der(0x30, &[&[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2]]);
    let oid = |n: u8| [0x06, 9, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 7, n];
    let cn = der(0x30, &[&[0x06, 3, 0x55, 4, 3], &der(0x0c, &[b"Karo Launcher"])]);
    let who = der(0x30, &[&der(0x30, &[&der(0x31, &[&cn])]), &[2, 1, 1]]);
    let info = der(0x30, &[&[2, 1, 1], &who, &sha, &ec, &der(0x04, &[sig.as_bytes()])]);
    let body = der(0x30, &[&[2, 1, 1], &der(0x31, &[&sha]), &der(0x30, &[&oid(1)]), &der(0xa0, &[cert]), &der(0x31, &[&info])]);
    let p7 = der(0x30, &[&oid(2), &der(0xa0, &[&body])]);
    z.add("META-INF/KARO.SF", sf.as_bytes(), 4);
    z.add("META-INF/KARO.EC", &p7, 4);
    z.add("META-INF/MANIFEST.MF", mf.as_bytes(), 4);
}

pub fn sign(mut z: Zip, keys: &Path) -> Vec<u8> {
    let (key, cert, spki) = identity(keys);
    v1(&mut z, &key, &cert);
    let at = z.body.len();
    let eocd = z.end(at);
    let mut chunks = vec![];
    let mut n = 0u32;
    for part in [&z.body, &z.dir, &eocd] {
        for c in part.chunks(1 << 20) {
            chunks.extend(Sha256::new().chain_update([0xa5]).chain_update((c.len() as u32).to_le_bytes()).chain_update(c).finalize());
            n += 1;
        }
    }
    let top = Sha256::new().chain_update([0x5a]).chain_update(n.to_le_bytes()).chain_update(chunks).finalize();
    let alg = 0x0201u32.to_le_bytes(); // ECDSA + SHA-256
    let entry = |d: &[u8]| pre(&pre(&[&alg[..], &pre(d)].concat()));
    let data = [entry(&top), pre(&pre(&cert)), pre(&[])].concat();
    let sig: DerSignature = key.sign(&data);
    let signer = [pre(&data), entry(sig.as_bytes()), pre(&spki)].concat();
    let block = pre(&pre(&signer));

    let mut pair = ((block.len() + 4) as u64).to_le_bytes().to_vec();
    pair.extend(0x7109_871au32.to_le_bytes());
    pair.extend(block);
    let size = ((pair.len() + 24) as u64).to_le_bytes();
    let whole = [&size[..], &pair, &size, b"APK Sig Block 42"].concat();
    let end = z.end(at + whole.len());
    [z.body, whole, z.dir, end].concat()
}
