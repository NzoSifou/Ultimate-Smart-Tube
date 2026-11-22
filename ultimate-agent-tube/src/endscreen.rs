//! Écrans de fin des vidéos : éléments placés par le créateur sur les dernières secondes (vidéo, playlist,
//! chaîne), avec leur position dans l'image. Seul le lecteur Android les renvoie sans compte ; gardés 6 h.
use crate::yt::agent;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static CACHE: Mutex<Option<HashMap<String, (Instant, String)>>> = Mutex::new(None);
const UA: &str = "com.google.android.youtube/20.10.38 (Linux; U; Android 14) gzip";

fn text(v: &Value) -> String {
    if let Some(s) = v["simpleText"].as_str() {
        return s.to_owned();
    }
    v["runs"].as_array().map(|r| r.iter().filter_map(|x| x["text"].as_str()).collect()).unwrap_or_default()
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

/// « e TAB genre TAB gauche TAB haut TAB largeur TAB rapport TAB début_ms TAB fin_ms TAB id TAB liste TAB titre TAB méta »
/// par élément (genre : VIDEO, PLAYLIST, CHANNEL ; positions en fraction de l'image ; id : vidéo ou chaîne).
pub fn get(id: &str) -> Result<String, String> {
    if let Some((t, s)) = CACHE.lock().unwrap().get_or_insert_default().get(id) {
        if t.elapsed() < Duration::from_secs(6 * 3600) {
            return Ok(s.clone());
        }
    }
    let body = json!({"videoId": id, "context": {"client": {"clientName": "ANDROID", "clientVersion": "20.10.38", "androidSdkVersion": 34, "hl": "fr", "gl": "FR"}}});
    let mut r = agent()
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("User-Agent", UA)
        .header("X-Youtube-Client-Name", "3")
        .header("X-Youtube-Client-Version", "20.10.38")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let mut o = String::new();
    for x in v["endscreen"]["endscreenRenderer"]["elements"].as_array().into_iter().flatten() {
        let e = &x["endscreenElementRenderer"];
        let style = e["style"].as_str().unwrap_or("");
        let (eid, list, meta) = match style {
            "VIDEO" => {
                let dur = e["thumbnailOverlays"].as_array().into_iter().flatten().map(|o| text(&o["thumbnailOverlayTimeStatusRenderer"]["text"])).find(|t| !t.is_empty()).unwrap_or_default();
                (e["endpoint"]["watchEndpoint"]["videoId"].as_str().unwrap_or("").to_owned(), String::new(), dur)
            }
            "PLAYLIST" => (
                e["endpoint"]["watchEndpoint"]["videoId"].as_str().unwrap_or("").to_owned(),
                e["endpoint"]["watchEndpoint"]["playlistId"].as_str().unwrap_or("").to_owned(),
                text(&e["playlistLength"]),
            ),
            "CHANNEL" => (e["endpoint"]["browseEndpoint"]["browseId"].as_str().unwrap_or("").to_owned(), String::new(), text(&e["metadata"])),
            // liens vers des sites, boutiques… : impossibles à ouvrir sur la TV
            _ => continue,
        };
        if eid.is_empty() {
            continue;
        }
        let f = |k: &str| e[k].as_f64().unwrap_or(0.0);
        let ms = |k: &str| e[k].as_str().and_then(|s| s.parse::<i64>().ok()).or_else(|| e[k].as_i64()).unwrap_or(0);
        o.push_str(&format!(
            "e\t{style}\t{:.5}\t{:.5}\t{:.5}\t{:.5}\t{}\t{}\t{eid}\t{list}\t{}\t{}\n",
            f("left"),
            f("top"),
            f("width"),
            f("aspectRatio").max(0.1),
            ms("startMs"),
            ms("endMs"),
            clean(&text(&e["title"])),
            clean(&meta)
        ));
    }
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 3000 {
        m.clear();
    }
    m.insert(id.to_owned(), (Instant::now(), o.clone()));
    Ok(o)
}
