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

fn label(cat: &str) -> &'static str {
    match cat {
        "exclusive_access" => "Accès exclusif",
        "selfpromo" => "Autopromotion",
        _ => "Sponsorisée",
    }
}

static PENDING: Mutex<Option<std::collections::VecDeque<String>>> = Mutex::new(None);
static WORKER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Cartes (lignes « h ») : étiquette SponsorBlock ajoutée aux badges des vidéos entièrement sponsorisées / en
/// accès exclusif déjà connues ; les autres sont demandées en arrière-plan (visibles au chargement suivant).
pub fn badges(body: String) -> String {
    let mut miss = Vec::new();
    let mut o = String::with_capacity(body.len() + 64);
    for l in body.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.first() == Some(&"h") && f.len() >= 10 && f[1].len() == 11 {
            match cached(f[1]) {
                Some(i) => {
                    if let Some(c) = i.full {
                        let mut g: Vec<String> = f.iter().map(|x| x.to_string()).collect();
                        g[9] = if g[9].is_empty() { label(&c).to_owned() } else { format!("{},{}", label(&c), g[9]) };
                        o.push_str(&g.join("\t"));
                        o.push('\n');
                        continue;
                    }
                }
                None => miss.push(f[1].to_owned()),
            }
        }
        o.push_str(l);
        o.push('\n');
    }
    if !miss.is_empty() {
        {
            let mut g = PENDING.lock().unwrap();
            let q = g.get_or_insert_default();
            for id in miss.into_iter().take(60) {
                if !q.contains(&id) {
                    q.push_back(id);
                }
            }
            q.truncate(400);
        }
        if !WORKER.swap(true, std::sync::atomic::Ordering::SeqCst) {
            std::thread::spawn(|| {
                loop {
                    let id = PENDING.lock().unwrap().get_or_insert_default().pop_front();
                    let Some(id) = id else { break };
                    if cached(&id).is_none() {
                        let _ = info(&id);
                        // poli avec l'API publique de SponsorBlock
                        std::thread::sleep(Duration::from_millis(150));
                    }
                }
                WORKER.store(false, std::sync::atomic::Ordering::SeqCst);
            });
        }
    }
    o
}
