//! Chapitres d'une vidéo tels que YouTube les affiche (ceux de la description, validés par YouTube, et les
//! chapitres automatiques) : réponse « next » du client Web, sans compte. Gardés 6 h.
use crate::yt::agent;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static CACHE: Mutex<Option<HashMap<String, (Instant, String)>>> = Mutex::new(None);

/// « C début_ms TAB titre » par chapitre (vide si la vidéo n'en a pas).
pub fn get(id: &str) -> String {
    if let Some((t, s)) = CACHE.lock().unwrap().get_or_insert_default().get(id) {
        if t.elapsed() < Duration::from_secs(6 * 3600) {
            return s.clone();
        }
    }
    let o = match fetch(id) {
        Ok(o) => o,
        Err(e) => {
            println!("chapitres {id} : {e}");
            return String::new();
        }
    };
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 3000 {
        m.clear();
    }
    m.insert(id.to_owned(), (Instant::now(), o.clone()));
    o
}

fn fetch(id: &str) -> Result<String, String> {
    let body = json!({"videoId": id, "context": {"client": {"clientName": "WEB", "clientVersion": "2.20251120.01.00", "hl": "fr", "gl": "FR"}}});
    let mut r = agent()
        .post("https://www.youtube.com/youtubei/v1/next?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "1")
        .header("X-Youtube-Client-Version", "2.20251120.01.00")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let bar = &v["playerOverlays"]["playerOverlayRenderer"]["decoratedPlayerBarRenderer"]["decoratedPlayerBarRenderer"]["playerBar"]["multiMarkersPlayerBarRenderer"];
    let maps = bar["markersMap"].as_array().cloned().unwrap_or_default();
    // chapitres du créateur d'abord, sinon les chapitres automatiques
    let pick = ["DESCRIPTION_CHAPTERS", "AUTO_CHAPTERS"]
        .iter()
        .find_map(|k| maps.iter().find(|m| m["key"].as_str() == Some(k)))
        .or_else(|| maps.iter().find(|m| m["value"]["chapters"].as_array().is_some_and(|c| !c.is_empty())));
    let mut o = String::new();
    for c in pick.and_then(|m| m["value"]["chapters"].as_array()).into_iter().flatten() {
        let c = &c["chapterRenderer"];
        let t = c["timeRangeStartMillis"].as_i64().unwrap_or(-1);
        if t < 0 {
            continue;
        }
        let title = c["title"]["simpleText"].as_str().map(str::to_owned).unwrap_or_else(|| {
            c["title"]["runs"].as_array().map(|r| r.iter().filter_map(|x| x["text"].as_str()).collect()).unwrap_or_default()
        });
        // miniature du chapitre (la plus grande, 336×188 : la taille de la rangée des chapitres de l'appli TV)
        let th = c["thumbnail"]["thumbnails"].as_array().and_then(|v| v.last()).and_then(|x| x["url"].as_str()).unwrap_or("");
        o.push_str(&format!("C {t}\t{}\t{th}\n", title.replace(['\t', '\n', '\r'], " ")));
    }
    // « les plus regardés » : 100 intensités (0 à 1) le long de la vidéo, courbe au-dessus de la barre
    let heat: Vec<String> = v["frameworkUpdates"]["entityBatchUpdate"]["mutations"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|m| m["payload"]["macroMarkersListEntity"]["markersList"]["markers"].as_array().filter(|a| !a.is_empty()))
        .map(|a| a.iter().map(|x| format!("{:.2}", x["intensityScoreNormalized"].as_f64().unwrap_or(0.0))).collect())
        .unwrap_or_default();
    if !heat.is_empty() {
        o.push_str(&format!("H {}
", heat.join(",")));
    }
    Ok(o)
}
