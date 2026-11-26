//! Paroles synchronisées des clips musicaux (LRCLIB, base libre), proposées comme une piste de sous-titres
//! « Paroles synchronisées » (piste n° LYRICS). Recherche par le titre de la vidéo (« Artiste - Titre (Clip
//! officiel) » nettoyé) ; gardée seulement si la durée du morceau colle à celle de la vidéo (sinon les paroles
//! seraient décalées). Résultats gardés en mémoire (y compris « rien trouvé »).
use crate::yt::agent;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

pub const LYRICS: usize = 500;

static CACHE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// Titre probablement musical (sinon aucune recherche).
pub fn musical(title: &str) -> bool {
    let t = title.to_lowercase();
    t.contains(" - ") || t.contains(" – ") || ["official video", "clip officiel", "official music", "official audio", "lyrics", "paroles", "audio officiel", "visualizer", "(clip", "[clip", "music video"].iter().any(|k| t.contains(k))
}

/// Titre nettoyé pour la recherche : sans « (Official Video) », « [Clip Officiel] », « ft. … », « | … ».
fn query(title: &str) -> String {
    let mut s = String::new();
    let mut depth = 0;
    for c in title.chars() {
        match c {
            '(' | '[' | '【' => depth += 1,
            ')' | ']' | '】' => depth = (depth - 1).max(0),
            _ if depth == 0 => s.push(c),
            _ => {}
        }
    }
    let s = s.split(['|', '/']).next().unwrap_or("").to_owned();
    let low = s.to_lowercase();
    let cut = [" ft.", " feat.", " ft ", " featuring ", " prod."].iter().filter_map(|k| low.find(k)).min().unwrap_or(s.len());
    s[..cut].replace(['–', '"', '“', '”'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cherche les paroles (au plus 3 s) ; « c début_ms TAB durée_ms TAB texte » comme les sous-titres.
pub fn find(id: &str, title: &str, dur_ms: u64) -> Option<String> {
    if let Some(r) = CACHE.lock().unwrap().get_or_insert_default().get(id) {
        return r.clone();
    }
    if !musical(title) || dur_ms == 0 {
        return None;
    }
    let q = query(title);
    let r = (|| -> Option<String> {
        let enc: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let mut resp = agent()
            .get(&format!("https://lrclib.net/api/search?q={enc}"))
            .header("User-Agent", "ultimate-agent-tube/0.1")
            .config()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .call()
            .ok()?;
        let v: Value = serde_json::from_str(&resp.body_mut().with_config().limit(8 << 20).read_to_string().ok()?).ok()?;
        let d = dur_ms as f64 / 1000.0;
        // morceau à moins de 6 s de la durée de la vidéo, le plus proche
        let best = v
            .as_array()?
            .iter()
            .filter(|x| x["syncedLyrics"].as_str().is_some_and(|l| !l.trim().is_empty()))
            .filter_map(|x| Some(((x["duration"].as_f64()? - d).abs(), x)))
            .filter(|(e, _)| *e <= 6.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))?
            .1;
        let lrc = best["syncedLyrics"].as_str()?;
        let mut lines: Vec<(i64, String)> = lrc
            .lines()
            .filter_map(|l| {
                let l = l.trim();
                let (ts, text) = l.strip_prefix('[')?.split_once(']')?;
                let (m, s) = ts.split_once(':')?;
                let ms = (m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok()?) * 1000.0;
                Some((ms as i64, text.trim().replace('\t', " ")))
            })
            .collect();
        lines.sort_by_key(|x| x.0);
        let mut o = String::new();
        for (i, (t, text)) in lines.iter().enumerate() {
            if text.is_empty() {
                continue;
            }
            let end = lines.get(i + 1).map_or(t + 6000, |n| n.0);
            o.push_str(&format!("c {t}\t{}\t{text}\n", (end - t).clamp(500, 8000)));
        }
        println!("paroles {id} : « {} » de {} ({} lignes)", best["trackName"].as_str().unwrap_or("?"), best["artistName"].as_str().unwrap_or("?"), lines.len());
        (!o.is_empty()).then_some(o)
    })();
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 5000 {
        m.clear();
    }
    m.insert(id.to_owned(), r.clone());
    r
}

/// Recherche lancée à l'avance (au lancement de la vidéo) : la liste des sous-titres n'attend pas.
pub fn warm(id: &str, title: &str, dur_ms: u64) {
    if !musical(title) || CACHE.lock().unwrap().get_or_insert_default().contains_key(id) {
        return;
    }
    let (id, title) = (id.to_owned(), title.to_owned());
    std::thread::spawn(move || {
        find(&id, &title, dur_ms);
    });
}
