//! Chat en direct d'un direct (InnerTube, client Web, sans compte) : lecture seule.
//!
//! GET /v1/chat?id=<vidéo>            → premier jeton (« chat en direct », tous les messages)
//! GET /v1/chat?id=<vidéo>&c=<jeton>  → nouveaux messages
//! Réponse : « c jeton », « w attente_ms », puis « m auteur TAB message » (« $ auteur TAB montant TAB message »
//! pour un Super Chat), dans l'ordre d'arrivée.
use crate::yt::agent;
use serde_json::{Value, json};

const CV: &str = "2.20251120.01.00";

fn post(ep: &str, body: Value) -> Result<Value, String> {
    let mut r = agent()
        .post(&format!("https://www.youtube.com/youtubei/v1/{ep}?prettyPrint=false"))
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "1")
        .header("X-Youtube-Client-Version", CV)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn ctx() -> Value {
    json!({"client": {"clientName": "WEB", "clientVersion": CV, "hl": "fr", "gl": "FR"}})
}

fn find<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(k).or_else(|| m.values().find_map(|x| find(x, k))),
        Value::Array(a) => a.iter().find_map(|x| find(x, k)),
        _ => None,
    }
}

fn runs(v: &Value) -> String {
    if let Some(s) = v["simpleText"].as_str() {
        return s.to_owned();
    }
    v["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| match r["text"].as_str() {
            Some(t) => t.to_owned(),
            // émoji : son raccourci (« :face-with-tears-of-joy: ») ou le caractère lui-même
            // (émojis propres à la chaîne : images, pas de caractère : ignorés)
            None if r["emoji"]["isCustomEmoji"].as_bool() == Some(true) => String::new(),
            None => r["emoji"]["emojiId"].as_str().filter(|e| e.chars().count() <= 4).map(str::to_owned).unwrap_or_default(),
        })
        .collect()
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ").trim().to_owned()
}

pub fn get(id: &str, cont: &str) -> Result<String, String> {
    let mut o = String::new();
    let cont = if cont.is_empty() {
        // premier appel : jeton du chat depuis la page de la vidéo ; « Chat en direct » (tous les messages)
        // plutôt que « Meilleurs messages » quand il est proposé
        let v = post("next", json!({"context": ctx(), "videoId": id}))?;
        let lc = find(&v, "liveChatRenderer").ok_or("pas de chat pour ce direct")?;
        let all = find(&lc["header"], "subMenuItems").and_then(|a| a.as_array()).and_then(|a| a.get(1)).and_then(|x| find(x, "continuation")).and_then(|c| c.as_str());
        let first = lc["continuations"][0].as_object().and_then(|m| m.values().next()).and_then(|x| x["continuation"].as_str());
        all.or(first).ok_or("chat indisponible")?.to_owned()
    } else {
        cont.to_owned()
    };
    let v = post("live_chat/get_live_chat", json!({"context": ctx(), "continuation": cont}))?;
    let lc = &v["continuationContents"]["liveChatContinuation"];
    let next = lc["continuations"][0].as_object().and_then(|m| m.values().next());
    let nc = next.and_then(|x| x["continuation"].as_str()).ok_or("chat terminé")?;
    let wait = next.and_then(|x| x["timeoutMs"].as_u64()).unwrap_or(5000).clamp(1500, 20000);
    o.push_str(&format!("c {nc}\nw {wait}\n"));
    for a in lc["actions"].as_array().into_iter().flatten() {
        let it = &a["addChatItemAction"]["item"];
        if let Some(m) = it.get("liveChatTextMessageRenderer") {
            let t = clean(&runs(&m["message"]));
            if !t.is_empty() {
                o.push_str(&format!("m {}\t{t}\n", clean(&runs(&m["authorName"]))));
            }
        } else if let Some(m) = it.get("liveChatPaidMessageRenderer") {
            o.push_str(&format!("$ {}\t{}\t{}\n", clean(&runs(&m["authorName"])), clean(&runs(&m["purchaseAmountText"])), clean(&runs(&m["message"]))));
        }
    }
    Ok(o)
}
