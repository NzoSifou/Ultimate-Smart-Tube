//! SponsorBlock : segments à sauter (sponsors, autopromo, remplissage…), étiquette des vidéos entièrement
//! sponsorisées / en accès exclusif, chapitres de la communauté. Demandés par préfixe de hachage (SponsorBlock ne
//! voit que les 4 premiers caractères du SHA-256 de l'id, jamais la vidéo) ; la réponse couvre toutes les vidéos
//! du préfixe, gardées 1 h.
use crate::yt::agent;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct Info {
    /// « g début_ms fin_ms catégorie »
    segs: String,
    /// vidéo entière : sponsor, selfpromo, exclusive_access
    full: Option<String>,
    /// « C début_ms TAB titre » (chapitres de la communauté)
    chaps: String,
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Info)>>> = Mutex::new(None);

const CATS: &str = "%5B%22sponsor%22,%22selfpromo%22,%22interaction%22,%22intro%22,%22outro%22,%22preview%22,%22music_offtopic%22,%22poi_highlight%22,%22filler%22,%22exclusive_access%22,%22chapter%22%5D";
const ACTS: &str = "%5B%22skip%22,%22poi%22,%22full%22,%22chapter%22%5D";

fn cached(id: &str) -> Option<Info> {
    CACHE.lock().unwrap().get_or_insert_default().get(id).filter(|(t, _)| t.elapsed() < Duration::from_secs(3600)).map(|x| x.1.clone())
}

fn info(id: &str) -> Result<Info, String> {
    if let Some(i) = cached(id) {
        return Ok(i);
    }
    let h = ring::digest::digest(&ring::digest::SHA256, id.as_bytes());
    let pre: String = h.as_ref()[..2].iter().map(|b| format!("{b:02x}")).collect();
    let url = format!("https://sponsor.ajay.app/api/skipSegments/{pre}?categories={CATS}&actionTypes={ACTS}");
    let mut all: HashMap<String, Info> = HashMap::new();
    match agent().get(&url).call() {
        // 404 : aucun segment pour ce préfixe
        Ok(r) if r.status().as_u16() == 404 => {}
        Ok(r) if r.status().as_u16() >= 400 => return Err(format!("SponsorBlock : HTTP {}", r.status())),
        Ok(mut r) => {
            let s = r.body_mut().with_config().limit(4 << 20).read_to_string().map_err(|e| e.to_string())?;
            let v: Value = serde_json::from_str(&s).map_err(|e| format!("SponsorBlock : {e}"))?;
            for vid in v.as_array().into_iter().flatten() {
                let Some(vid_id) = vid["videoID"].as_str() else { continue };
                let mut i = Info::default();
                let mut chaps: Vec<(i64, String)> = Vec::new();
                for g in vid["segments"].as_array().into_iter().flatten() {
                    let (a, b) = (g["segment"][0].as_f64().unwrap_or(0.0), g["segment"][1].as_f64().unwrap_or(0.0));
                    let cat = g["category"].as_str().unwrap_or("sponsor");
                    match g["actionType"].as_str().unwrap_or("skip") {
                        "full" => i.full = Some(cat.to_owned()),
                        "chapter" => {
                            let t = g["description"].as_str().unwrap_or("").replace(['\t', '\n', '\r'], " ");
                            if !t.trim().is_empty() {
                                chaps.push(((a * 1000.0) as i64, t.trim().to_owned()));
                            }
                        }
                        // moment fort (poi_highlight) : un instant, début = fin
                        _ if b > a || cat == "poi_highlight" => i.segs.push_str(&format!("g {} {} {cat}\n", (a * 1000.0) as i64, (b * 1000.0) as i64)),
                        _ => {}
                    }
                }
                // chapitres de la communauté : le premier part du début de la vidéo
                chaps.sort();
                if !chaps.is_empty() {
                    if chaps[0].0 > 1000 {
                        chaps.insert(0, (0, "Début".into()));
                    }
                    i.chaps = chaps.iter().map(|(t, s)| format!("C {t}\t{s}\n")).collect();
                }
                all.insert(vid_id.to_owned(), i);
            }
        }
        Err(e) => return Err(format!("SponsorBlock : {e}")),
    }
    let me = all.get(id).cloned().unwrap_or_default();
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 20000 {
        m.clear();
    }
    let now = Instant::now();
    // les autres vidéos du même préfixe : connues sans nouvelle requête
    for (k, v) in all {
        m.insert(k, (now, v));
    }
    m.insert(id.to_owned(), (now, me.clone()));
    Ok(me)
}

/// Segments de la vidéo, puis « F catégorie » si elle est entièrement sponsorisée / en accès exclusif.
pub fn segments(id: &str) -> Result<String, String> {
    let i = info(id)?;
    Ok(i.segs + &i.full.map(|f| format!("F {f}\n")).unwrap_or_default())
}

/// Chapitres de la communauté (pour une vidéo sans chapitres YouTube).
pub fn chapters(id: &str) -> String {
    info(id).map(|i| i.chaps).unwrap_or_default()
}

/// Vidéos entièrement sponsorisées / autopromotion / accès exclusif parmi `ids` : « F id catégorie ». Les vidéos
/// pas encore connues sont demandées à SponsorBlock en parallèle (8 à la fois ; une réponse couvre tout un
/// préfixe, donc souvent plusieurs cartes d'un coup).
pub fn full_many(ids: &[&str]) -> String {
    let todo: std::collections::VecDeque<String> = ids.iter().filter(|i| cached(i).is_none()).map(|i| i.to_string()).collect();
    if !todo.is_empty() {
        let q = std::sync::Arc::new(Mutex::new(todo));
        let hs: Vec<_> = (0..8)
            .map(|_| {
                let q = q.clone();
                std::thread::spawn(move || {
                    loop {
                        let id = q.lock().unwrap().pop_front();
                        let Some(id) = id else { break };
                        if cached(&id).is_none() {
                            let _ = info(&id);
                        }
                    }
                })
            })
            .collect();
        for h in hs {
            let _ = h.join();
        }
    }
    ids.iter().filter_map(|i| cached(i).and_then(|x| x.full).map(|c| format!("F {i} {c}\n"))).collect()
}
