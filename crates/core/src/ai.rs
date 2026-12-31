//! Yapay zekâ istekleri. Anahtarı kullanıcı kendisi girer; yalnız telefonda durur ve yalnız
//! seçtiği servise gider. Anahtar yoksa soru, seçilen asistanın kendi uygulamasında açılır.
use crate::app::{Req, NET_AI};
use crate::weather::Json;

pub struct Service {
    pub name: &'static str,
    pub package: &'static str,
    /// Anahtarsız kullanım: sorunun ekleneceği adres
    pub web: &'static str,
    pub model: &'static str,
    /// Anahtarın alındığı yer
    pub keys: &'static str,
}
pub const SERVICES: [Service; 3] = [
    Service { name: "Claude", package: "com.anthropic.claude", web: "https://claude.ai/new?q=", model: "claude-haiku-5-5", keys: "platform.claude.com" },
    Service { name: "ChatGPT", package: "com.openai.chatgpt", web: "https://chatgpt.com/?q=", model: "gpt-6.2-sol", keys: "platform.openai.com" },
    Service { name: "Gemini", package: "com.google.android.apps.bard", web: "https://gemini.google.com/app", model: "gemini-3.5-flash", keys: "aistudio.google.com" },
];

pub fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
pub fn encode(s: &str) -> String {
    s.trim().bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `talk`: (ben mi, yazı) sırasıyla konuşma; son öğe sorudur.
pub fn request(k: usize, model: &str, key: &str, talk: &[(bool, String)]) -> Req {
    let h = |a: &str, b: &str| (a.to_string(), b.to_string());
    let m = quote(model);
    let turn = |me: &str, it: &str, body: &dyn Fn(&str) -> String| {
        talk.iter().map(|(a, x)| format!(r#"{{"role":"{}",{}}}"#, if *a { me } else { it }, body(&quote(x)))).collect::<Vec<_>>().join(",")
    };
    let plain = turn("user", "assistant", &|t| format!(r#""content":{t}"#));
    let json = h("Content-Type", "application/json");
    let (url, head, body) = match k {
        0 => (
            "https://api.anthropic.com/v1/messages".to_string(),
            vec![json, h("x-api-key", key), h("anthropic-version", "2023-06-01")],
            format!(r#"{{"model":{m},"max_tokens":900,"messages":[{plain}]}}"#),
        ),
        1 => (
            "https://api.openai.com/v1/chat/completions".to_string(),
            vec![json, h("Authorization", &format!("Bearer {key}"))],
            format!(r#"{{"model":{m},"messages":[{plain}]}}"#),
        ),
        _ => (
            format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", encode(model)),
            vec![json, h("x-goog-api-key", key)],
            format!(r#"{{"contents":[{}]}}"#, turn("user", "model", &|t| format!(r#""parts":[{{"text":{t}}}]"#))),
        ),
    };
    Req { tag: NET_AI, url, head, post: Some(body) }
}

/// Üç servisin yanıtından metni alır.
pub fn answer(s: &str) -> Option<String> {
    let j = Json::parse(s)?;
    let first = |x: &Json, k: &str| x.get(k)?.list().first().cloned();
    let join = |v: &[Json]| {
        let t: Vec<&str> = v.iter().filter_map(|p| p.get("text")?.text()).collect();
        (!t.is_empty()).then(|| t.join(" "))
    };
    let t = j
        .get("content")
        .and_then(|c| join(c.list()))
        .or_else(|| Some(first(&j, "choices")?.get("message")?.get("content")?.text()?.to_string()))
        .or_else(|| join(first(&j, "candidates")?.get("content")?.get("parts")?.list()))?;
    // Kutucuk düz yazı gösterir: vurgu işaretleri ayıklanır.
    Some(t.replace("**", "").replace('#', "").replace('`', "").trim().to_string())
}

/// Hata gövdesindeki açıklama
pub fn trouble(s: &str) -> Option<String> {
    let at = s.find('{')?;
    let j = Json::parse(&s[at..])?;
    Some(j.get("error")?.get("message")?.text()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_and_answers() {
        for k in 0..3 {
            let r = request(k, "m", "gizli", &[(true, "Merhaba".into()), (false, "Selam".into()), (true, "Tırnak \" ve\nsatır \\".into())]);
            let b = Json::parse(r.post.as_ref().unwrap()).expect("geçerli JSON");
            assert!(!r.url.contains("gizli") && !r.post.unwrap().contains("gizli"), "anahtar yalnız başlıkta");
            assert!(r.head.iter().any(|h| h.1.contains("gizli")));
            assert!(k == 2 || b.get("model").is_some());
        }
        assert_eq!(answer(r#"{"content":[{"type":"text","text":"**Merhaba**"}]}"#).unwrap(), "Merhaba");
        assert_eq!(answer(r#"{"choices":[{"message":{"content":"iki"}}]}"#).unwrap(), "iki");
        assert_eq!(answer(r#"{"candidates":[{"content":{"parts":[{"text":"üç"}]}}]}"#).unwrap(), "üç");
        assert_eq!(trouble(r#"HTTP 401 {"error":{"message":"bad key"}}"#).unwrap(), "bad key");
    }
}
