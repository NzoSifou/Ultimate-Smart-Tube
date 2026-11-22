//! SponsorBlock : segments à sauter (sponsors, autopromo…), demandés par préfixe de hachage
//! (SponsorBlock ne voit que les 4 premiers caractères du SHA-256 de l'id, jamais la vidéo).
use crate::yt::agent;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static CACHE: Mutex<Option<HashMap<String, (Instant, String)>>> = Mutex::new(None);

const CATS: &str = "%5B%22sponsor%22,%22selfpromo%22,%22interaction%22,%22intro%22,%22outro%22,%22preview%22,%22music_offtopic%22,%22poi_highlight%22%5D";

/// « g début_ms fin_ms catégorie » par segment (vide si aucun).
pub fn segments(id: &str) -> Result<String, String> {
    if let Some((t, s)) = CACHE.lock().unwrap().get_or_insert_default().get(id) {
        if t.elapsed() < Duration::from_secs(3600) {
            return Ok(s.clone());
        }
    }
    let h = ring::digest::digest(&ring::digest::SHA256, id.as_bytes());
    let pre: String = h.as_ref()[..2].iter().map(|b| format!("{b:02x}")).collect();
    let url = format!("https://sponsor.ajay.app/api/skipSegments/{pre}?categories={CATS}&actionTypes=%5B%22skip%22,%22poi%22%5D");
    let mut o = String::new();
    match agent().get(&url).call() {
        // 404 : aucun segment pour ce préfixe
        Ok(r) if r.status().as_u16() == 404 => {}
        Ok(r) if r.status().as_u16() >= 400 => return Err(format!("SponsorBlock : HTTP {}", r.status())),
        Ok(mut r) => {
            let s = r.body_mut().with_config().limit(4 << 20).read_to_string().map_err(|e| e.to_string())?;
            let v: Value = serde_json::from_str(&s).map_err(|e| format!("SponsorBlock : {e}"))?;
            for vid in v.as_array().into_iter().flatten().filter(|x| x["videoID"].as_str() == Some(id)) {
                for g in vid["segments"].as_array().into_iter().flatten() {
                    let (a, b) = (g["segment"][0].as_f64().unwrap_or(0.0), g["segment"][1].as_f64().unwrap_or(0.0));
                    // moment fort (poi_highlight) : un instant, début = fin
                    if b > a || g["category"].as_str() == Some("poi_highlight") {
                        o.push_str(&format!("g {} {} {}\n", (a * 1000.0) as i64, (b * 1000.0) as i64, g["category"].as_str().unwrap_or("sponsor")));
                    }
                }
            }
        }
        Err(e) => return Err(format!("SponsorBlock : {e}")),
    }
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 5000 {
        m.clear();
    }
    m.insert(id.to_owned(), (Instant::now(), o.clone()));
    Ok(o)
}
