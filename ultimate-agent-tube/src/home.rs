//! Accueil recommandé (comme l'appli YouTube TV) : InnerTube `browse` client TVHTML5 avec le jeton OAuth du compte.
//! La réponse est parcourue de façon générique : chaque `shelfRenderer` devient une rangée, chaque `tileRenderer` vidéo une carte.
use crate::acct::{self, Acct};
use crate::yt::agent;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TV_VER: &str = "7.20260707.07.00";
const TV_UA: &str = "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/25.lts.30.1034943-gold (unlike Gecko), Unknown_TV_Unknown_0/Unknown (Unknown, Unknown)";

#[derive(Clone)]
pub struct Tile {
    pub id: String,
    pub title: String,
    pub ch: String,
    pub meta: String,
    pub dur: String,
    pub live: bool,
}

#[derive(Clone)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<Tile>,
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Arc<Vec<Shelf>>)>>> = Mutex::new(None);

fn text(v: &Value) -> String {
    if let Some(s) = v["simpleText"].as_str() {
        return s.to_owned();
    }
    v["runs"].as_array().map(|r| r.iter().filter_map(|x| x["text"].as_str()).collect::<String>()).unwrap_or_default()
}

fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find(x, key)),
        _ => None,
    }
}

fn tile(t: &Value) -> Option<Tile> {
    let id = t["onSelectCommand"]["watchEndpoint"]["videoId"].as_str()?.to_owned();
    let md = &t["metadata"]["tileMetadataRenderer"];
    let mut lines: Vec<String> = md["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| {
            l["lineRenderer"]["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|i| text(&i["lineItemRenderer"]["text"]))
                .filter(|s| !s.trim().is_empty() && s.trim() != "•")
                .collect::<Vec<_>>()
                .join(" • ")
        })
        .filter(|s| !s.is_empty())
        .collect();
    let ch = if lines.is_empty() { String::new() } else { lines.remove(0) };
    let ov = find(&t["header"], "thumbnailOverlayTimeStatusRenderer");
    let dur = ov.map(|o| text(&o["text"])).unwrap_or_default();
    let live = ov.is_some_and(|o| o["style"].as_str() == Some("LIVE")) || dur.eq_ignore_ascii_case("live") || dur.eq_ignore_ascii_case("en direct");
    Some(Tile { id, title: text(&md["title"]), ch, meta: lines.join(" • "), dur, live })
}

fn walk(v: &Value, out: &mut Vec<Shelf>, cur: Option<usize>) {
    match v {
        Value::Object(m) => {
            if let Some(sh) = m.get("shelfRenderer") {
                let title = text(&sh["headerRenderer"]["shelfHeaderRenderer"]["title"]);
                out.push(Shelf { title, items: vec![] });
                let i = out.len() - 1;
                walk(&sh["content"], out, Some(i));
                return;
            }
            if let Some(t) = m.get("tileRenderer") {
                if let (Some(i), Some(t)) = (cur, tile(t)) {
                    out[i].items.push(t);
                }
                return;
            }
            for x in m.values() {
                walk(x, out, cur);
            }
        }
        Value::Array(a) => {
            for x in a {
                walk(x, out, cur);
            }
        }
        _ => {}
    }
}

fn fetch(a: &Acct) -> Result<Vec<Shelf>, String> {
    let tok = acct::token(a)?;
    let body = json!({
        "context": {"client": {"clientName": "TVHTML5", "clientVersion": TV_VER, "userAgent": TV_UA, "hl": "fr", "gl": "FR"}},
        "browseId": "default"
    });
    let mut r = agent()
        .post("https://www.youtube.com/youtubei/v1/browse?prettyPrint=false")
        .header("Authorization", &format!("Bearer {tok}"))
        .header("User-Agent", TV_UA)
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "7")
        .header("X-Youtube-Client-Version", TV_VER)
        .header("Origin", "https://www.youtube.com")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    if st != 200 {
        return Err(format!("browse {st} : {}", s.chars().take(300).collect::<String>()));
    }
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all("data");
    let _ = std::fs::write("data/home_debug.json", &s);
    let logged = v["responseContext"]["serviceTrackingParams"].to_string().contains("logged_in\",\"value\":\"1");
    let mut out = Vec::new();
    walk(&v, &mut out, None);
    out.retain(|s| !s.items.is_empty());
    println!(
        "accueil « {} » : {} rangées, {} vidéos (connecté : {logged})",
        a.name,
        out.len(),
        out.iter().map(|s| s.items.len()).sum::<usize>()
    );
    Ok(out)
}

/// Accueil du compte, gardé 5 min.
pub fn get(a: &Acct) -> Result<Arc<Vec<Shelf>>, String> {
    if let Some((t, v)) = CACHE.lock().unwrap().get_or_insert_default().get(&a.id) {
        if t.elapsed() < Duration::from_secs(300) {
            return Ok(v.clone());
        }
    }
    let v = Arc::new(fetch(a)?);
    CACHE.lock().unwrap().get_or_insert_default().insert(a.id.clone(), (Instant::now(), v.clone()));
    let ids: Vec<String> = v.iter().flat_map(|s| s.items.iter().take(8)).filter(|t| !t.live).map(|t| t.id.clone()).take(40).collect();
    std::thread::spawn(move || crate::yt::prefetch(ids));
    Ok(v)
}
