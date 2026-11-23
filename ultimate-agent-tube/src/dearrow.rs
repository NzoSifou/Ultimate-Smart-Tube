//! DeArrow : titres et miniatures proposés par la communauté (titres sans racolage, image tirée de la vidéo
//! au lieu de la miniature officielle). Demandés par préfixe de hachage, comme SponsorBlock : DeArrow ne voit
//! que les 4 premiers caractères du SHA-256 de l'id. Cache 1 h.
use crate::yt::agent;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Brand {
    pub title: Option<String>,
    /// instant (s) de l'image choisie par la communauté
    pub time: Option<f64>,
    /// sinon, image à un instant tiré au hasard par DeArrow (comportement par défaut de l'extension)
    pub rand: Option<f64>,
}

type Map = Arc<HashMap<String, Brand>>;
/// préfixe -> (expiration, marques des vidéos de ce préfixe)
static CACHE: Mutex<Option<HashMap<String, (Instant, Map)>>> = Mutex::new(None);
/// préfixes en cours de téléchargement (pas deux fois le même)
static FLIGHT: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static THUMBS: Mutex<Option<HashMap<String, Arc<Vec<u8>>>>> = Mutex::new(None);
/// requêtes simultanées vers DeArrow (au-delà, il coupe les connexions)
static SLOTS: (Mutex<usize>, std::sync::Condvar) = (Mutex::new(0), std::sync::Condvar::new());
const MAX_PAR: usize = 8;

fn fetch_limited(pre: &str) -> Result<HashMap<String, Brand>, String> {
    {
        let mut n = SLOTS.0.lock().unwrap();
        while *n >= MAX_PAR {
            n = SLOTS.1.wait(n).unwrap();
        }
        *n += 1;
    }
    let r = fetch(pre);
    *SLOTS.0.lock().unwrap() -= 1;
    SLOTS.1.notify_one();
    r
}

fn prefix(id: &str) -> String {
    let h = ring::digest::digest(&ring::digest::SHA256, id.as_bytes());
    h.as_ref()[..2].iter().map(|b| format!("{b:02x}")).collect()
}

/// Proposition retenue : la première (DeArrow les trie) si elle est verrouillée ou sans vote négatif,
/// et seulement si ce n'est pas « l'original ».
fn brand(v: &Value) -> Brand {
    let ok = |x: &&Value| x["locked"].as_bool() == Some(true) || x["votes"].as_i64().unwrap_or(-1) >= 0;
    let pick = |k: &str| v[k].as_array().and_then(|a| a.iter().find(ok)).filter(|x| x["original"].as_bool() != Some(true));
    let title = pick("titles")
        .and_then(|x| x["title"].as_str())
        // « > » devant un mot : casse à garder telle quelle (consigne de formatage), pas à afficher
        .map(|t| t.trim_start_matches('>').replace(" >", " ").replace(['\t', '\n', '\r'], " ").trim().to_owned())
        .filter(|t| !t.is_empty());
    let time = pick("thumbnails").and_then(|x| x["timestamp"].as_f64()).filter(|t| *t >= 0.0);
    let dur = v["videoDuration"].as_f64().unwrap_or(0.0);
    let rand = v["randomTime"].as_f64().filter(|r| dur > 0.0 && *r > 0.0 && *r < 1.0).map(|r| (r * dur * 1000.0).round() / 1000.0);
    Brand { title, time, rand }
}

fn fetch(pre: &str) -> Result<HashMap<String, Brand>, String> {
    let url = format!("https://sponsor.ajay.app/api/branding/{pre}");
    let mut m = HashMap::new();
    match agent().get(&url).call() {
        Ok(r) if r.status().as_u16() == 404 => {}
        Ok(r) if r.status().as_u16() >= 400 => return Err(format!("HTTP {}", r.status())),
        Ok(mut r) => {
            let s = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| e.to_string())?;
            let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
            for (id, b) in v.as_object().into_iter().flatten() {
                let b = brand(b);
                if b.title.is_some() || b.time.is_some() || b.rand.is_some() {
                    m.insert(id.clone(), b);
                }
            }
        }
        Err(e) => return Err(e.to_string()),
    }
    Ok(m)
}

/// Marques des vidéos `ids` : téléchargement en parallèle des préfixes manquants, au plus `budget` d'attente
/// (ce qui arrive après sert à la prochaine demande).
/// Comptes dont une TV affiche les titres DeArrow (préchauffage du cache pour leur accueil).
static WANT: Mutex<Option<HashSet<String>>> = Mutex::new(None);

pub fn want(acct: &str) {
    WANT.lock().unwrap().get_or_insert_default().insert(acct.to_owned());
}

/// Toutes les 45 min (avant l'expiration du cache, 1 h), redemande à DeArrow les vidéos de l'accueil des comptes
/// concernés : à l'ouverture suivante, les titres sont tous là tout de suite (DeArrow est lent à froid).
pub fn warm_loop() {
    loop {
        std::thread::sleep(Duration::from_secs(45 * 60));
        let ids: Vec<String> = WANT.lock().unwrap().get_or_insert_default().iter().cloned().collect();
        for id in ids {
            let Some(a) = crate::acct::accounts().into_iter().find(|a| a.id == id) else { continue };
            let Ok(home) = crate::home::get(&a, false) else { continue };
            let vids: Vec<String> = home.iter().flat_map(|s| s.items.iter()).map(|t| t.id.clone()).filter(|v| v.len() == 11).collect();
            let refs: Vec<&str> = vids.iter().map(String::as_str).collect();
            let m = lookup(&refs, Duration::from_secs(60));
            println!("DeArrow : accueil de « {} » préchauffé ({} vidéos, {} marques)", a.name, refs.len(), m.len());
        }
    }
}

pub fn lookup(ids: &[&str], budget: Duration) -> HashMap<String, Brand> {
    let t0 = Instant::now();
    let pres: Vec<(String, &str)> = ids.iter().map(|id| (prefix(id), *id)).collect();
    let (tx, rx) = mpsc::channel::<()>();
    let mut launched = 0;
    {
        let now = Instant::now();
        let mut c = CACHE.lock().unwrap();
        let c = c.get_or_insert_default();
        let mut f = FLIGHT.lock().unwrap();
        let f = f.get_or_insert_default();
        let mut seen = HashSet::new();
        for (p, _) in &pres {
            if !seen.insert(p.clone()) || c.get(p).is_some_and(|x| x.0 > now) || f.contains(p) {
                continue;
            }
            f.insert(p.clone());
            launched += 1;
            let (p, tx) = (p.clone(), tx.clone());
            std::thread::spawn(move || {
                let r = fetch_limited(&p);
                // échec : on réessaiera dans 5 min
                let (ttl, m) = match r {
                    Ok(m) => (3600, m),
                    Err(e) => {
                        println!("DeArrow {p} : {e}");
                        (300, HashMap::new())
                    }
                };
                let mut c = CACHE.lock().unwrap();
                let c = c.get_or_insert_default();
                if c.len() > 20000 {
                    c.clear();
                }
                c.insert(p.clone(), (Instant::now() + Duration::from_secs(ttl), Arc::new(m)));
                FLIGHT.lock().unwrap().get_or_insert_default().remove(&p);
                let _ = tx.send(());
            });
        }
    }
    drop(tx);
    for _ in 0..launched {
        let left = budget.saturating_sub(t0.elapsed());
        if left.is_zero() || rx.recv_timeout(left).is_err() {
            break;
        }
    }
    let c = CACHE.lock().unwrap();
    let c = c.as_ref();
    let mut out = HashMap::new();
    for (p, id) in &pres {
        if let Some(b) = c.and_then(|c| c.get(p)).and_then(|x| x.1.get(*id)) {
            out.insert(id.to_string(), b.clone());
        }
    }
    if launched > 0 {
        println!("DeArrow : {} vidéos, {launched} préfixes demandés, {} marques en {} ms", ids.len(), out.len(), t0.elapsed().as_millis());
    }
    out
}

/// Titres DeArrow dans les rangées texte (lignes « h » : titre en 7e colonne ; « f » du fil : 6e).
pub fn apply(body: String) -> String {
    let ids: Vec<&str> = body
        .lines()
        .filter(|l| l.starts_with("h\t") || l.starts_with("f\t"))
        .filter_map(|l| l.split('\t').nth(1))
        .filter(|id| id.len() == 11)
        .collect();
    if ids.is_empty() {
        return body;
    }
    let m = lookup(&ids, Duration::from_millis(900));
    if m.iter().all(|b| b.1.title.is_none()) {
        return body;
    }
    let mut o = String::with_capacity(body.len() + 256);
    for l in body.lines() {
        let col = if l.starts_with("h\t") { 6 } else if l.starts_with("f\t") { 5 } else { usize::MAX };
        let t = l.split('\t').nth(1).and_then(|id| m.get(id)).and_then(|b| b.title.as_deref());
        match t {
            Some(t) if col != usize::MAX => {
                for (i, f) in l.split('\t').enumerate() {
                    if i > 0 {
                        o.push('\t');
                    }
                    o.push_str(if i == col { t } else { f });
                }
            }
            _ => o.push_str(l),
        }
        o.push('\n');
    }
    o
}

/// Miniature DeArrow (image de la vidéo choisie par la communauté), w×(w·9/16) en JPEG ; None si aucune.
pub fn thumb(id: &str, w: u32) -> Option<Arc<Vec<u8>>> {
    let b = lookup(&[id], Duration::from_millis(1500)).remove(id)?;
    let t = b.time.or(b.rand)?;
    let w = if w == 0 { 640 } else { w.min(1280) };
    let key = format!("{id}/{w}/{t}");
    if let Some(b) = THUMBS.lock().unwrap().get_or_insert_default().get(&key) {
        return Some(b.clone());
    }
    let url = format!("https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID={id}&time={t}");
    let mut r = agent().get(&url).call().ok()?;
    // 204 : image pas encore générée par DeArrow (on garde la miniature officielle cette fois)
    if r.status().as_u16() != 200 {
        return None;
    }
    let b = r.body_mut().with_config().limit(4 << 20).read_to_vec().ok()?;
    let img = image::load_from_memory(&b).ok()?;
    let h = w * 9 / 16;
    let rgb = img.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = Vec::with_capacity(64 << 10);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8).ok()?;
    let out = Arc::new(out);
    let mut g = THUMBS.lock().unwrap();
    let g = g.get_or_insert_default();
    if g.len() > 3000 {
        g.clear();
    }
    g.insert(key, out.clone());
    Some(out)
}
