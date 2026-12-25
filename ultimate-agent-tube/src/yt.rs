//! Extraction YouTube (InnerTube) : session visiteur + /player (client VISIONOS, URL directes sans JS).
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use ureq::Agent;

const VUA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const WUA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

pub fn agent() -> &'static Agent {
    static A: OnceLock<Agent> = OnceLock::new();
    A.get_or_init(|| {
        Agent::config_builder()
            // IPv4 obligatoire : les URL googlevideo sont liées à l'IP publique (partagée en NAT avec les TV)
            .ip_family(ureq::config::IpFamily::Ipv4Only)
            .timeout_global(Some(Duration::from_secs(15)))
            .http_status_as_error(false)
            .build()
            .into()
    })
}

/// Session visiteur anonyme : cookies + X-Goog-Visitor-Id, réutilisée pour toutes les requêtes.
struct Visitor {
    cookie: String,
    vd: String,
    at: Instant,
}

static VIS: Mutex<Option<Visitor>> = Mutex::new(None);

fn new_visitor() -> Result<Visitor, String> {
    let t = Instant::now();
    let mut r = agent()
        .get("https://www.youtube.com/watch?v=jNQXAC9IVRw&bpctr=9999999999&has_verified=1")
        .header("User-Agent", WUA)
        .header("Accept-Language", "en-us,en;q=0.5")
        .header("Cookie", "PREF=hl=en&tz=UTC; SOCS=CAI")
        .call()
        .map_err(|e| e.to_string())?;
    let mut cookie = String::from("PREF=hl=en&tz=UTC; SOCS=CAI");
    for v in r.headers().get_all("set-cookie") {
        if let Some(kv) = v.to_str().ok().and_then(|s| s.split(';').next()) {
            cookie.push_str("; ");
            cookie.push_str(kv.trim());
        }
    }
    let body = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| e.to_string())?;
    let vd = body.split("\"VISITOR_DATA\":\"").nth(1).and_then(|s| s.split('"').next()).ok_or("VISITOR_DATA introuvable")?.to_owned();
    println!("session visiteur créée en {} ms", t.elapsed().as_millis());
    Ok(Visitor { cookie, vd, at: Instant::now() })
}

fn visitor(force: bool) -> Result<(String, String), String> {
    let mut g = VIS.lock().unwrap();
    if force || g.as_ref().is_none_or(|v| v.at.elapsed() > Duration::from_secs(4 * 3600)) {
        *g = Some(new_visitor()?);
    }
    let v = g.as_ref().unwrap();
    Ok((v.cookie.clone(), v.vd.clone()))
}

pub fn warm() {
    if let Err(e) = visitor(false) {
        println!("préchauffage session visiteur: {e}");
    }
}

#[derive(Clone, Debug)]
pub struct Fmt {
    pub itag: i64,
    pub mime: String,
    pub codec: String,
    pub w: i64,
    pub h: i64,
    pub fps: i64,
    pub br: i64,
    pub clen: u64,
    pub hdr: bool,
    /// courbe HDR : « pq » (HDR10) ou « hlg »
    pub tf: &'static str,
    pub drc: bool,
    /// écart de volume avec la cible de YouTube (dB, positif = trop fort), pour la normalisation
    pub loud: f64,
    pub def_audio: bool,
    /// piste audio (doublage) : identifiant YouTube (« fr.10 ») et nom (« Français (FR) original »)
    pub atrack: String,
    pub aname: String,
    pub url: String,
}

#[derive(Clone)]
pub struct Player {
    pub title: String,
    pub dur_ms: u64,
    pub fmts: Vec<Fmt>,
    pub exp: Instant,
    pub live: bool,
    /// pistes de sous-titres : (langue, nom, adresse, automatiques)
    pub cc: Vec<(String, String, String, bool)>,
    /// planches de miniatures pour l'avance rapide (spécification YouTube)
    pub sb: String,
    /// direct : durée d'un segment (s), retour en arrière possible (DVR), fenêtre maximale (s)
    pub seg: i64,
    pub dvr: bool,
    pub maxdvr: i64,
}

static CACHE: OnceLock<Mutex<HashMap<String, Player>>> = OnceLock::new();

fn player_req(id: &str, cookie: &str, vd: &str) -> Result<Value, String> {
    let body = json!({
        "context": {"client": {
            "clientName": "VISIONOS", "clientVersion": "1.02", "deviceMake": "Apple", "deviceModel": "RealityDevice17,1",
            "userAgent": VUA, "osName": "visionOS", "osVersion": "26.5.23O471", "hl": "en", "timeZone": "UTC", "utcOffsetMinutes": 0
        }},
        "videoId": id,
        "playbackContext": {"contentPlaybackContext": {"html5Preference": "HTML5_PREF_WANTS"}},
        "contentCheckOk": true, "racyCheckOk": true
    });
    let mut r = agent()
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", VUA)
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "101")
        .header("X-Youtube-Client-Version", "1.02")
        .header("Origin", "https://www.youtube.com")
        .header("X-Goog-Visitor-Id", vd)
        .header("Cookie", cookie)
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn parse(v: &Value) -> Result<Player, String> {
    let ps = &v["playabilityStatus"];
    if ps["status"] != "OK" {
        return Err(format!("{} : {}", ps["status"].as_str().unwrap_or("?"), ps["reason"].as_str().unwrap_or("")));
    }
    // direct en cours : la TV rejoint le bord du direct ; rediffusion non traitée (segments) : elle part du début
    let live = v["videoDetails"]["isLive"].as_bool() == Some(true);
    let sd = &v["streamingData"];
    let exp = sd["expiresInSeconds"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(21600);
    let mut fmts = Vec::new();
    for f in sd["adaptiveFormats"].as_array().into_iter().flatten() {
        let Some(url) = f["url"].as_str() else { continue };
        let mime = f["mimeType"].as_str().unwrap_or("");
        let codec = mime.split("codecs=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_owned();
        let tc = f["colorInfo"]["transferCharacteristics"].as_str().unwrap_or("");
        let hdr = tc.contains("SMPTEST2084") || tc.contains("ARIB_STD_B67") || f["qualityLabel"].as_str().is_some_and(|q| q.contains("HDR"));
        let num = |k: &str| f[k].as_i64().or_else(|| f[k].as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
        fmts.push(Fmt {
            itag: num("itag"),
            mime: mime.split(';').next().unwrap_or("").to_owned(),
            codec,
            w: num("width"),
            h: num("height"),
            fps: num("fps"),
            br: num("bitrate"),
            clen: num("contentLength") as u64,
            hdr,
            tf: if tc.contains("ARIB_STD_B67") { "hlg" } else if hdr { "pq" } else { "" },
            drc: f["isDrc"].as_bool().unwrap_or(false),
            loud: f["loudnessDb"].as_f64().or_else(|| v["playerConfig"]["audioConfig"]["loudnessDb"].as_f64()).unwrap_or(0.0),
            def_audio: f["audioTrack"]["audioIsDefault"].as_bool().unwrap_or(true),
            atrack: f["audioTrack"]["id"].as_str().unwrap_or("").to_owned(),
            aname: f["audioTrack"]["displayName"].as_str().unwrap_or("").to_owned(),
            url: url.to_owned(),
        });
    }
    if fmts.is_empty() {
        return Err("aucun format à URL directe".into());
    }
    let cc = v["captions"]["playerCaptionsTracklistRenderer"]["captionTracks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let name = t["name"]["simpleText"].as_str().map(str::to_owned).or_else(|| t["name"]["runs"].as_array().map(|r| r.iter().filter_map(|x| x["text"].as_str()).collect()))?;
            Some((t["languageCode"].as_str()?.to_owned(), name, t["baseUrl"].as_str()?.to_owned(), t["kind"].as_str() == Some("asr")))
        })
        .collect();
    // planches de miniatures ; direct : « live: » + spécification du direct (une image par segment)
    let sb = match v["storyboards"]["playerStoryboardSpecRenderer"]["spec"].as_str() {
        Some(s) => s.to_owned(),
        None => v["storyboards"]["playerLiveStoryboardSpecRenderer"]["spec"].as_str().map(|s| format!("live:{s}")).unwrap_or_default(),
    };
    let f0 = &sd["adaptiveFormats"][0];
    let numv = |x: &Value| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
    Ok(Player {
        sb,
        seg: numv(&f0["targetDurationSec"]),
        // champ souvent absent du client TV : les anciens segments restent pourtant servis
        dvr: v["videoDetails"]["isLiveDvrEnabled"].as_bool().unwrap_or(true),
        maxdvr: numv(&f0["maxDvrDurationSec"]),
        cc,
        title: v["videoDetails"]["title"].as_str().unwrap_or("").to_owned(),
        dur_ms: sd["adaptiveFormats"][0]["approxDurationMs"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0),
        fmts,
        exp: Instant::now() + Duration::from_secs(if live { 60 } else { exp.saturating_sub(600) }),
        live,
    })
}

/// Adresses en cache d'une vidéo oubliées (la TV en redemande de neuves après des refus 403).
pub fn forget(id: &str) -> Option<Player> {
    let p = uncache(id);
    if let Ok((_, vd)) = visitor(false) {
        crate::pot::drop_token(&vd);
    }
    p
}

/// Adresses en cache d'une vidéo retirées (jeton PO gardé).
pub fn uncache(id: &str) -> Option<Player> {
    CACHE.get().and_then(|c| c.lock().unwrap().remove(id))
}

/// IP publique changée : plus aucune adresse en cache n'est valable.
pub fn forget_all() {
    if let Some(c) = CACHE.get() {
        c.lock().unwrap().clear();
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Formats d'une vidéo, avec cache jusqu'à 10 min avant expiration des URL.
pub fn player(id: &str) -> Result<(Player, bool), String> {
    let c = CACHE.get_or_init(Default::default);
    if let Some(p) = c.lock().unwrap().get(id) {
        if p.exp > Instant::now() {
            return Ok((p.clone(), true));
        }
    }
    // session visiteur vérifiée au plus toutes les 5 min (ou tout de suite si la TV a signalé des refus) : certaines
    // sessions reçoivent des adresses que googlevideo coupe au-delà du premier Mo (403), toutes vidéos confondues
    // (une seule vérification à la fois : le préchargement résout 40 vidéos en parallèle)
    let check = {
        let mut g = CHECKED.lock().unwrap();
        let due = SUSPECT.swap(false, Relaxed) || g.is_none_or(|t| t.elapsed() > Duration::from_secs(300));
        if due {
            *g = Some(Instant::now());
        }
        due
    };
    let mut tries = 0;
    loop {
        let (mut ck, mut vd) = visitor(tries > 0)?;
        let mut r = parse(&player_req(id, &ck, &vd)?);
        if matches!(&r, Err(e) if e.starts_with("LOGIN_REQUIRED")) {
            // session visiteur grillée : on en refait une et on réessaie une fois
            (ck, vd) = visitor(true)?;
            r = parse(&player_req(id, &ck, &vd)?);
        }
        let mut p = r?;
        // 3e essai : sans jeton PO (un jeton refusé suffit à faire couper les adresses)
        if tries < 2 {
            if let Some(token) = crate::pot::token(&vd) {
                let token = url_encode(&token);
                for f in &mut p.fmts {
                    f.url.push(if f.url.contains('?') { '&' } else { '?' });
                    f.url.push_str("pot=");
                    f.url.push_str(&token);
                }
            }
        }
        if check && !p.live && tries < 2 && !far_ok(&p) {
            tries += 1;
            println!("session visiteur refusée par googlevideo (403 au-delà du premier Mo) : nouvelle session, essai {}", tries + 1);
            crate::pot::drop_token(&vd);
            forget_all();
            continue;
        }
        c.lock().unwrap().insert(id.to_owned(), p.clone());
        return Ok((p, false));
    }
}

static SUSPECT: AtomicBool = AtomicBool::new(false);
static CHECKED: Mutex<Option<Instant>> = Mutex::new(None);

/// La TV a reçu des refus (403) : la prochaine résolution vérifie la session visiteur.
pub fn suspect() {
    SUSPECT.store(true, Relaxed);
}

/// Les adresses servent-elles au-delà du premier Mo ? (une session refusée n'a que ~1 Mo par fichier)
/// Vidéo ET son vérifiés (en parallèle) : le son peut être refusé seul (son coupé, image qui continue).
fn far_ok(p: &Player) -> bool {
    let big = |audio: bool| p.fmts.iter().filter(|f| f.mime.starts_with("audio") == audio && f.clen > 3 << 20).max_by_key(|f| f.clen);
    let ok = |f: &Fmt| {
        let off = (f.clen / 2).min(8 << 20);
        match agent().get(&f.url).header("User-Agent", VUA).header("Range", &format!("bytes={off}-{}", off + 1023)).call() {
            Ok(r) => r.status().as_u16() != 403,
            Err(_) => true,
        }
    };
    std::thread::scope(|sc| {
        let a = big(true).map(|f| sc.spawn(move || ok(f)));
        big(false).is_none_or(|f| ok(f)) && a.is_none_or(|h| h.join().unwrap_or(true))
    })
}

/// Capacités de l'appareil, transmises par la TV.
#[derive(Clone)]
pub struct Caps {
    pub codecs: Vec<String>, // ordre de préférence : av01, vp9, avc1
    pub max_h: i64,
    pub max_fps: i64,
    pub hdr: bool,
    pub audio: Vec<String>, // ordre de préférence : opus, mp4a
    /// « Volume stable » : piste au volume normalisé (DRC) quand YouTube en propose une
    pub drc: bool,
    /// piste audio choisie (identifiant YouTube) ; vide : celle par défaut
    pub atrack: String,
}

/// Pistes audio d'une vidéo (doublages) : (identifiant, nom, par défaut), dans l'ordre de YouTube.
pub fn atracks(p: &Player) -> Vec<(String, String, bool)> {
    let mut v: Vec<(String, String, bool)> = Vec::new();
    for f in p.fmts.iter().filter(|f| f.mime.starts_with("audio/") && !f.atrack.is_empty()) {
        if !v.iter().any(|x| x.0 == f.atrack) {
            // le client du serveur répond en anglais : nom français d'après le code de langue (« fr-FR.4 »)
            let code = f.atrack.split('.').next().unwrap_or("");
            let (lang, region) = code.split_once('-').unwrap_or((code, ""));
            let name = match lang_fr(lang) {
                Some(n) if region.is_empty() => n.to_owned(),
                Some(n) => format!("{n} ({region})"),
                None => f.aname.split(" original").next().unwrap_or(&f.aname).to_owned(),
            };
            let orig = f.aname.contains("original");
            v.push((f.atrack.clone(), if orig { format!("{name} original") } else { name }, f.def_audio));
        }
    }
    // ordre alphabétique des noms, accents ignorés (comme l'appli TV)
    let key = |n: &str| n.to_lowercase().chars().map(|c| match c { 'à' | 'â' | 'ä' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'î' | 'ï' => 'i', 'ô' | 'ö' => 'o', 'ù' | 'û' | 'ü' => 'u', 'ç' => 'c', c => c }).collect::<String>();
    v.sort_by_key(|t| key(&t.1));
    v
}

/// Nom français d'une langue (code ISO 639-1), pour les pistes audio.
fn lang_fr(l: &str) -> Option<&'static str> {
    Some(match l {
        "fr" => "Français",
        "en" => "Anglais",
        "es" => "Espagnol",
        "de" => "Allemand",
        "it" => "Italien",
        "pt" => "Portugais",
        "nl" => "Néerlandais",
        "pl" => "Polonais",
        "ru" => "Russe",
        "uk" => "Ukrainien",
        "tr" => "Turc",
        "ar" => "Arabe",
        "hi" => "Hindi",
        "bn" => "Bengali",
        "ta" => "Tamoul",
        "te" => "Télougou",
        "ml" => "Malayalam",
        "mr" => "Marathi",
        "ja" => "Japonais",
        "ko" => "Coréen",
        "zh" => "Chinois",
        "th" => "Thaï",
        "vi" => "Vietnamien",
        "id" => "Indonésien",
        "ms" => "Malais",
        "fil" => "Filipino",
        "he" => "Hébreu",
        "el" => "Grec",
        "sv" => "Suédois",
        "da" => "Danois",
        "no" | "nb" => "Norvégien",
        "fi" => "Finnois",
        "cs" => "Tchèque",
        "ro" => "Roumain",
        "hu" => "Hongrois",
        _ => return None,
    })
}

pub fn fam(codec: &str) -> &'static str {
    if codec.starts_with("av01") {
        "av01"
    } else if codec.starts_with("vp9") || codec.starts_with("vp09") {
        "vp9"
    } else if codec.starts_with("avc1") {
        "avc1"
    } else {
        "?"
    }
}

/// Qualité au sens de YouTube (« 1080p ») : le petit côté, pour qu'une vidéo verticale 1080×1920 soit « 1080p ».
pub fn qual(f: &Fmt) -> i64 {
    if f.w > 0 { f.w.min(f.h) } else { f.h }
}

/// Hauteur d'image que le décodeur de la TV sait lire : 2160 (un Short de 1790×2896 n'affiche rien).
fn fits(f: &Fmt) -> bool {
    f.h <= 2160
}

/// Qualités lisibles par cette TV (codec, images/s, HDR), de la meilleure à la moins bonne (⚙ → Qualité).
pub fn quals(p: &Player, c: &Caps) -> Vec<i64> {
    let mut v: Vec<i64> = p
        .fmts
        .iter()
        .filter(|f| f.mime.starts_with("video/") && fits(f) && f.fps <= c.max_fps && (c.hdr || !f.hdr) && c.codecs.iter().any(|x| x == fam(&f.codec)))
        .map(qual)
        .collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup();
    v
}

/// Meilleure vidéo (hauteur max, puis codec préféré, puis fps, puis débit) + meilleure audio (Opus > AAC).
pub fn pick<'a>(p: &'a Player, c: &Caps) -> (Option<&'a Fmt>, Option<&'a Fmt>) {
    let rank = |f: &Fmt| c.codecs.iter().position(|x| x == fam(&f.codec)).map(|i| (c.codecs.len() - i) as i64);
    let v = p
        .fmts
        .iter()
        .filter(|f| f.mime.starts_with("video/") && fits(f) && qual(f) <= c.max_h && f.fps <= c.max_fps && (c.hdr || !f.hdr) && rank(f).is_some())
        // HDR accepté : à hauteur égale, la version HDR passe devant
        .max_by_key(|f| (qual(f), c.hdr && f.hdr, rank(f).unwrap(), f.fps, f.br));
    let a = p
        .fmts
        .iter()
        .filter(|f| f.mime.starts_with("audio/"))
        .max_by_key(|f| (!c.atrack.is_empty() && f.atrack == c.atrack, f.def_audio, f.drc == c.drc, c.audio.iter().rev().position(|x| f.codec.starts_with(x.as_str())), f.br));
    (v, a)
}

static THUMBS: OnceLock<Mutex<HashMap<String, std::sync::Arc<Vec<u8>>>>> = OnceLock::new();

/// Short ? Vidéo verticale : YouTube crée alors une miniature verticale (« oar2 » / « oardefault ») ; réponse gardée.
pub fn is_short(id: &str) -> bool {
    static C: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, bool>>> = std::sync::LazyLock::new(Default::default);
    if let Some(&b) = C.lock().unwrap().get(id) {
        return b;
    }
    // vidéo verticale (miniature « oar2 » ou « oardefault ») de 3 min au plus : un Short pour YouTube
    let ok = |n: &str| agent().head(&format!("https://i.ytimg.com/vi/{id}/{n}")).call().is_ok_and(|r| r.status().as_u16() == 200);
    let b = ok("oar2.jpg") || ok("oardefault.jpg");
    C.lock().unwrap().insert(id.to_owned(), b);
    b
}

fn ytimg(id: &str, name: &str) -> Option<Vec<u8>> {
    let mut r = agent().get(&format!("https://i.ytimg.com/vi/{id}/{name}")).call().ok()?;
    if r.status().as_u16() != 200 {
        return None;
    }
    r.body_mut().with_config().limit(4 << 20).read_to_vec().ok()
}

/// Miniature 16:9 réduite à `w` px de large (hq720 si elle existe, sinon hqdefault recadrée), JPEG q82.
fn thumb_hd(id: &str, w: u32) -> Option<Vec<u8>> {
    use image::{GenericImageView, imageops::FilterType};
    let (img, crop) = match ytimg(id, "hq720.jpg") {
        Some(b) => (image::load_from_memory(&b).ok()?, false),
        None => (image::load_from_memory(&ytimg(id, "hqdefault.jpg")?).ok()?, true),
    };
    let img = if crop {
        // hqdefault est en 4:3 avec bandes noires : on garde la bande 16:9 centrale
        let (iw, ih) = img.dimensions();
        let ch = iw * 9 / 16;
        img.crop_imm(0, (ih - ch.min(ih)) / 2, iw, ch.min(ih))
    } else {
        img
    };
    let rgb = img.resize_exact(w, w * 9 / 16, FilterType::Triangle).to_rgb8();
    let mut out = Vec::with_capacity(64 << 10);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

/// Miniature JPEG via i.ytimg.com, gardée en mémoire : la TV la reçoit en clair sur le LAN.
/// w = 0 : mqdefault 320x180 telle quelle ; sinon version HD réduite à w px.
/// Largeur des miniatures demandée par les TV (dernière requête) : celle des miniatures préparées d'avance.
pub static THUMB_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(640);
/// File des miniatures à préparer d'avance (id, Short) et ids déjà demandés (vidée à 20 000).
static WARM_TX: OnceLock<Mutex<std::sync::mpsc::Sender<(String, bool)>>> = OnceLock::new();
static WARM_SEEN: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();

/// Miniature d'une carte envoyée à une TV : préparée d'avance en arrière-plan (téléchargée, réduite, en cache),
/// pour que la TV la reçoive aussitôt (2 ms au lieu d'environ 120 ms) quand elle la demande.
pub fn warm_thumb(id: &str, short: bool) {
    if id.len() != 11 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return;
    }
    {
        let mut seen = WARM_SEEN.get_or_init(Default::default).lock().unwrap();
        if seen.len() > 20_000 {
            seen.clear();
        }
        if !seen.insert(format!("{id}{}", short as u8)) {
            return;
        }
    }
    let tx = WARM_TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
        let rx = std::sync::Arc::new(Mutex::new(rx));
        // 6 ouvriers : une page entière en quelques centaines de ms, sans saturer YouTube
        for _ in 0..6 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                loop {
                    let Ok((id, short)) = rx.lock().unwrap().recv() else { return };
                    let _ = if short { thumb_short(&id) } else { thumb(&id, THUMB_W.load(std::sync::atomic::Ordering::Relaxed)) };
                }
            });
        }
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send((id.to_owned(), short));
}

pub fn thumb(id: &str, w: u32) -> Result<std::sync::Arc<Vec<u8>>, String> {
    let c = THUMBS.get_or_init(Default::default);
    let key = format!("{id}/{w}");
    if let Some(t) = c.lock().unwrap().get(&key) {
        return Ok(t.clone());
    }
    let b = if w > 0 { thumb_hd(id, w.min(1280)) } else { None }.or_else(|| ytimg(id, "mqdefault.jpg")).ok_or("miniature introuvable")?;
    let b = std::sync::Arc::new(b);
    let id = key.as_str();
    let mut g = c.lock().unwrap();
    if g.len() > 4000 {
        g.clear();
    }
    g.insert(id.to_owned(), b.clone());
    Ok(b)
}

/// Miniature verticale d'un Short (sardefault 9:16 recadrée en 2:3 comme l'appli TV), 340×510, gardée en mémoire.
pub fn thumb_short(id: &str) -> Result<std::sync::Arc<Vec<u8>>, String> {
    use image::{GenericImageView, imageops::FilterType};
    let c = THUMBS.get_or_init(Default::default);
    let key = format!("{id}/s");
    if let Some(t) = c.lock().unwrap().get(&key) {
        return Ok(t.clone());
    }
    // certains Shorts n'ont que oar2 (vertical) ; en dernier recours la miniature 16:9, recadrée au centre
    let b = ["sardefault.jpg", "oardefault.jpg", "oar2.jpg", "hq720.jpg", "hqdefault.jpg"].iter().find_map(|n| ytimg(id, n)).ok_or("miniature introuvable")?;
    let img = image::load_from_memory(&b).map_err(|e| e.to_string())?;
    let (iw, ih) = img.dimensions();
    // découpe 2:3 au centre (en hauteur pour une image verticale, en largeur pour une image horizontale)
    let (cw, ch) = if iw * 3 > ih * 2 { (ih * 2 / 3, ih) } else { (iw, (iw * 3 / 2).min(ih)) };
    let rgb = img.crop_imm((iw - cw) / 2, (ih - ch) / 2, cw, ch).resize_exact(340, 510, FilterType::Triangle).to_rgb8();
    let mut out = Vec::with_capacity(48 << 10);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode(rgb.as_raw(), 340, 510, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    let out = std::sync::Arc::new(out);
    c.lock().unwrap().insert(key, out.clone());
    Ok(out)
}

/// Pistes de sous-titres : « t indice TAB langue TAB nom TAB auto(0/1) ».
pub fn cc_list(id: &str) -> Result<String, String> {
    let (p, _) = player(id)?;
    let mut o = String::new();
    const LANGS: [(&str, &str); 16] = [("fr", "Français"), ("en", "Anglais"), ("es", "Espagnol"), ("de", "Allemand"), ("it", "Italien"), ("pt", "Portugais"), ("nl", "Néerlandais"), ("ja", "Japonais"), ("ko", "Coréen"), ("zh", "Chinois"), ("ru", "Russe"), ("ar", "Arabe"), ("hi", "Hindi"), ("tr", "Turc"), ("pl", "Polonais"), ("sv", "Suédois")];
    for (i, (l, n, _, a)) in p.cc.iter().enumerate() {
        let base = l.split('-').next().unwrap_or(l);
        let name = match LANGS.iter().find(|x| x.0 == base) {
            Some((_, f)) => format!("{f}{}", if *a { " (générés automatiquement)" } else { "" }),
            None => n.clone(),
        };
        o.push_str(&format!("t {i}\t{l}\t{}\t{}\n", name.replace(['\t', '\n'], " "), *a as u8));
    }
    // (traduction automatique de YouTube, « &tlang=fr » : refusée depuis le serveur, page anti-robot « Sorry… » ;
    // cc_text sait la demander pour une piste 1000 + n si un jour elle redevient possible)
    // traduction locale (Ultimate Translate Tube, mt_url) : piste 2000 + n traduite en français, quand la vidéo n'a
    // pas de sous-titres français ; source : piste manuelle avant automatique, anglais d'abord, puis les langues
    // voisines et le japonais (de, es, it, nl, ca, pt, ja : le service passe par l'anglais) ; seulement si le
    // service répond (MT_OK)
    let has_fr = p.cc.iter().any(|(l, ..)| l.split('-').next() == Some("fr"));
    if !has_fr && (MT_OK.load(std::sync::atomic::Ordering::Relaxed) || mt_file(id).is_some_and(|p| std::path::Path::new(&p).exists())) {
        let pick = |auto: bool| MT_SRC.iter().find_map(|s| p.cc.iter().position(|(l, _, _, a)| l.split('-').next() == Some(*s) && *a == auto));
        if let Some(i) = pick(false).or_else(|| pick(true)) {
            o.push_str(&format!("t {}\tfr\tFrançais (traduit)\t0\n", 2000 + i));
        }
    }
    Ok(o)
}

/// Langues que Ultimate Translate Tube sait traduire en français (modèles Firefox tiny, via l'anglais sauf pour en).
const MT_SRC: [&str; 8] = ["en", "de", "es", "it", "nl", "ca", "pt", "ja"];

/// Ultimate Translate Tube joignable (vérifié toutes les 10 s par mt_watch) : sinon « Français (traduit) » n'est plus
/// proposé, la lecture continue sans.
static MT_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Serveur local joignable (GET /health toutes les 10 s).
static MT_LOCAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// MT_OK = au moins un moteur utilisable (clé DeepL ou Google pas mise de côté, ou serveur local joignable).
fn mt_refresh() {
    let ok = mt_key(0).is_some() || mt_key(1).is_some() || (!crate::admin::get("mt_url").is_empty() && MT_LOCAL.load(std::sync::atomic::Ordering::Relaxed));
    if MT_OK.swap(ok, std::sync::atomic::Ordering::Relaxed) != ok {
        println!("traduction des sous-titres : {}", if ok { "un moteur est disponible, piste « Français (traduit) » proposée" } else { "aucun moteur disponible, piste « Français (traduit) » retirée" });
    }
}

/// Surveille le serveur local (GET /health, 3 s au plus) et la disponibilité des moteurs.
pub fn mt_watch() {
    let a: Agent = Agent::config_builder().timeout_global(Some(Duration::from_secs(3))).http_status_as_error(false).build().into();
    loop {
        let base = crate::admin::get("mt_url");
        let ok = !base.is_empty() && a.get(&format!("{}/health", base.trim_end_matches('/'))).call().is_ok_and(|r| r.status() == 200);
        if MT_LOCAL.swap(ok, std::sync::atomic::Ordering::Relaxed) != ok && !base.is_empty() {
            println!("traduction des sous-titres : serveur local {}", if ok { "joignable" } else { "injoignable" });
        }
        mt_refresh();
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// Moteur de traduction épuisé (quota ou clé refusée) : instant (s depuis l'époque) avant lequel il n'est pas
/// réessayé (24 h après le refus ; DeepL 0, Google 1).
static MT_OFF: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];

fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Clé du moteur n (0 DeepL, 1 Google) si réglée et pas mise de côté.
fn mt_key(n: usize) -> Option<String> {
    let k = crate::admin::get(["mt_deepl", "mt_google"][n]);
    (!k.is_empty() && MT_OFF[n].load(std::sync::atomic::Ordering::Relaxed) <= now_s()).then_some(k)
}

enum MtErr {
    /// quota épuisé ou clé refusée : moteur mis de côté 24 h
    Off(String),
    Other(String),
}

/// Lignes par paquets de 20 000 caractères au plus (DeepL refuse plus de 128 Kio par requête, Google conseille 30 000).
fn mt_chunks(lines: &[String]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![vec![]];
    let mut n = 0;
    for l in lines {
        if n + l.len() > 20_000 && !out.last().unwrap().is_empty() {
            out.push(vec![]);
            n = 0;
        }
        n += l.len() + 1;
        out.last_mut().unwrap().push(l.clone());
    }
    out
}

/// Réponse JSON d'un moteur en ligne ; 456 (DeepL : quota), 403 (clé ou crédit), 429 (trop de requêtes) : moteur de côté.
fn mt_post(name: &str, url: &str, auth: Option<String>, body: Value) -> Result<Value, MtErr> {
    let mut rq = agent().post(url).header("Content-Type", "application/json");
    if let Some(a) = &auth {
        rq = rq.header("Authorization", a);
    }
    let mut r = rq.send(body.to_string()).map_err(|e| MtErr::Other(format!("{name} : {e}")))?;
    let st = r.status().as_u16();
    let txt = r.body_mut().with_config().limit(8 << 20).read_to_string().unwrap_or_default();
    match st {
        200 => serde_json::from_str(&txt).map_err(|e| MtErr::Other(format!("{name} : {e}"))),
        403 | 429 | 456 => Err(MtErr::Off(format!("{name} : {st} {}", txt.chars().take(200).collect::<String>()))),
        _ => Err(MtErr::Other(format!("{name} : {st} {}", txt.chars().take(200).collect::<String>()))),
    }
}

/// DeepL : texte d'un bloc (un sous-titre par ligne, lignes gardées), et le même texte en « contexte » (non
/// facturé) pour que les phrases coupées entre deux sous-titres soient comprises.
fn mt_deepl(key: &str, lang: &str, lines: &[String]) -> Result<Vec<String>, MtErr> {
    let host = if key.ends_with(":fx") { "api-free.deepl.com" } else { "api.deepl.com" };
    let mut out = Vec::with_capacity(lines.len());
    for c in mt_chunks(lines) {
        let body = json!({"text": [c.join("\n")], "source_lang": lang.to_uppercase(), "target_lang": "FR", "context": c.join(" "), "preserve_formatting": true});
        let v = mt_post("DeepL", &format!("https://{host}/v2/translate"), Some(format!("DeepL-Auth-Key {key}")), body)?;
        let t = v["translations"][0]["text"].as_str().ok_or_else(|| MtErr::Other("DeepL : réponse vide".into()))?;
        out.extend(t.split('\n').map(str::to_owned));
    }
    Ok(out)
}

/// Google Cloud Translation (v2) : texte d'un bloc, un sous-titre par ligne.
fn mt_google(key: &str, lang: &str, lines: &[String]) -> Result<Vec<String>, MtErr> {
    let mut out = Vec::with_capacity(lines.len());
    for c in mt_chunks(lines) {
        let body = json!({"q": [c.join("\n")], "source": lang, "target": "fr", "format": "text"});
        let v = mt_post("Google", &format!("https://translation.googleapis.com/language/translate/v2?key={key}"), None, body)?;
        let t = v["data"]["translations"][0]["translatedText"].as_str().ok_or_else(|| MtErr::Other("Google : réponse vide".into()))?;
        let got: Vec<String> = t.split('\n').map(str::to_owned).collect();
        if got.len() == c.len() {
            out.extend(got);
            continue;
        }
        // Google fusionne parfois deux lignes : paquet retraduit en liste, une entrée par sous-titre (128 au plus par
        // requête), correspondance garantie mais moins de contexte
        for b in c.chunks(128) {
            let v = mt_post("Google", &format!("https://translation.googleapis.com/language/translate/v2?key={key}"), None, json!({"q": b, "source": lang, "target": "fr", "format": "text"}))?;
            let a = v["data"]["translations"].as_array().ok_or_else(|| MtErr::Other("Google : réponse vide".into()))?;
            out.extend(a.iter().map(|x| x["translatedText"].as_str().unwrap_or("").replace('\n', " ")));
        }
    }
    Ok(out)
}

/// Ultimate Translate Tube (serveur local, mt_url).
fn mt_local(lang: &str, lines: &[String]) -> Result<Vec<String>, MtErr> {
    let base = crate::admin::get("mt_url");
    let mut r = agent().post(&format!("{}/translate?from={lang}&to=fr", base.trim_end_matches('/'))).header("Content-Type", "text/plain; charset=utf-8").send(lines.join("\n")).map_err(|e| {
        MT_LOCAL.store(false, std::sync::atomic::Ordering::Relaxed); // jusqu'au prochain /health réussi
        mt_refresh();
        MtErr::Other(format!("serveur local : {e}"))
    })?;
    let tr = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| MtErr::Other(e.to_string()))?;
    Ok(tr.split('\n').map(str::to_owned).collect())
}

/// Traductions enregistrées : data/mt/<id vidéo>.gz (piste française, « c début TAB durée TAB texte » par ligne,
/// gzip), gardées 5 ans ; servies à toutes les TV sans rien redemander aux moteurs.
const MT_DIR: &str = "data/mt";
const MT_KEEP_S: u64 = 5 * 365 * 86_400;

fn mt_file(id: &str) -> Option<String> {
    (id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| format!("{MT_DIR}/{id}.gz"))
}

fn mt_load(id: &str) -> Option<String> {
    use std::io::Read;
    let f = std::fs::File::open(mt_file(id)?).ok()?;
    let mut s = String::new();
    flate2::read::GzDecoder::new(f).read_to_string(&mut s).ok()?;
    (!s.is_empty()).then_some(s)
}

fn mt_save(id: &str, text: &str) {
    use std::io::Write;
    let Some(p) = mt_file(id) else { return };
    let _ = std::fs::create_dir_all(MT_DIR);
    let tmp = format!("{p}.part");
    let r = std::fs::File::create(&tmp).and_then(|f| {
        let mut e = flate2::write::GzEncoder::new(f, flate2::Compression::best());
        e.write_all(text.as_bytes())?;
        e.finish().map(|_| ())
    });
    match r.and_then(|_| std::fs::rename(&tmp, &p)) {
        Ok(()) => println!("traduction {id} enregistrée ({} octets compressés)", std::fs::metadata(&p).map_or(0, |m| m.len())),
        Err(e) => println!("traduction {id} non enregistrée : {e}"),
    }
}

/// Une fois par jour : supprime les traductions enregistrées il y a plus de 5 ans.
pub fn mt_clean() {
    loop {
        let (mut n, mut kept) = (0, 0);
        if let Ok(rd) = std::fs::read_dir(MT_DIR) {
            for e in rd.flatten() {
                let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > MT_KEEP_S);
                if old && std::fs::remove_file(e.path()).is_ok() {
                    n += 1;
                } else {
                    kept += 1;
                }
            }
        }
        println!("traductions enregistrées : {kept} gardées, {n} de plus de 5 ans supprimées");
        std::thread::sleep(Duration::from_secs(86_400));
    }
}

/// Piste n traduite en français : DeepL, sinon Google, sinon le serveur local (mt_url) ; mêmes temps, texte
/// traduit ligne à ligne. Gardée en mémoire (200 pistes au plus) : rouvrir la vidéo ou rechanger de piste est immédiat.
fn cc_translated(id: &str, i: usize) -> Result<String, String> {
    static CACHE: std::sync::Mutex<Option<HashMap<String, String>>> = std::sync::Mutex::new(None);
    let key = format!("{id}/{i}");
    if let Some(t) = CACHE.lock().unwrap().get_or_insert_default().get(&key) {
        return Ok(t.clone());
    }
    if let Some(t) = mt_load(id) {
        return Ok(t);
    }
    let lang = player(id)?.0.cc.get(i).map(|c| c.0.split('-').next().unwrap_or("en").to_string()).unwrap_or_else(|| "en".into());
    if !MT_SRC.contains(&lang.as_str()) {
        return Err(format!("traduction : langue {lang} non prise en charge"));
    }
    let src = cc_text(id, i)?;
    let cues: Vec<(&str, &str, &str)> = src.lines().filter_map(|l| {
        let mut f = l.strip_prefix("c ")?.splitn(3, '\t');
        Some((f.next()?, f.next()?, f.next()?))
    }).collect();
    // une ligne par sous-titre (les retours à la ligne « ⏎ » d'un même sous-titre sont joints)
    let lines: Vec<String> = cues.iter().map(|c| c.2.replace(" ⏎ ", " ").replace('\n', " ")).collect();
    let mut errs = vec![];
    let mut done = None;
    // Google d'abord (500 000 caractères gratuits chaque mois), puis DeepL (offre gratuite non renouvelée), puis le serveur local
    for n in [1, 0, 2] {
        let t = std::time::Instant::now();
        let (name, r) = match n {
            0 => match mt_key(0) { Some(k) => ("DeepL", mt_deepl(&k, &lang, &lines)), None => continue },
            1 => match mt_key(1) { Some(k) => ("Google", mt_google(&k, &lang, &lines)), None => continue },
            _ if !crate::admin::get("mt_url").is_empty() && MT_LOCAL.load(std::sync::atomic::Ordering::Relaxed) => ("serveur local", mt_local(&lang, &lines)),
            _ => continue,
        };
        match r {
            Ok(tr) if tr.len() == cues.len() => {
                println!("sous-titres {id} traduits par {name} ({lang} → fr) : {} lignes en {} ms", cues.len(), t.elapsed().as_millis());
                done = Some(tr);
                break;
            }
            Ok(tr) => errs.push(format!("{name} : {} lignes reçues pour {}", tr.len(), cues.len())),
            Err(MtErr::Off(e)) => {
                MT_OFF[n].store(now_s() + 86_400, std::sync::atomic::Ordering::Relaxed);
                println!("traduction : {e} ; {name} mis de côté 24 h");
                mt_refresh();
                errs.push(e);
            }
            Err(MtErr::Other(e)) => errs.push(e),
        }
    }
    let Some(tr) = done else {
        println!("sous-titres {id} non traduits : {}", errs.join(" ; "));
        return Err(format!("traduction impossible ({})", errs.join(" ; ")));
    };
    let out: String = cues.iter().zip(tr).map(|((s, d, _), t)| format!("c {s}\t{d}\t{}\n", t.replace('\t', " "))).collect();
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() >= 200 {
        m.clear();
    }
    m.insert(key, out.clone());
    drop(g);
    mt_save(id, &out);
    Ok(out)
}

/// Texte d'une piste : « c début_ms TAB durée_ms TAB texte » (⏎ = retour à la ligne).
pub fn cc_text(id: &str, i: usize) -> Result<String, String> {
    if i >= 2000 {
        return cc_translated(id, i - 2000);
    }
    let (p, _) = player(id)?;
    // piste 1000 + n : la piste n traduite en français par YouTube
    let (src, tl) = if i >= 1000 { (i - 1000, "&tlang=fr") } else { (i, "") };
    let (_, _, u, _) = p.cc.get(src).ok_or("piste inconnue")?;
    let mut r = agent().get(&format!("{u}&fmt=json3{tl}")).call().map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    if s.trim().is_empty() {
        return Err("sous-titres vides".into());
    }
    let v: Value = serde_json::from_str(&s).map_err(|e| format!("sous-titres : {e} ({})", s.chars().take(160).collect::<String>().replace(['\n', '\r'], " ")))?;
    let mut o = String::with_capacity(s.len() / 3);
    for e in v["events"].as_array().into_iter().flatten() {
        let t: String = e["segs"].as_array().into_iter().flatten().filter_map(|x| x["utf8"].as_str()).collect();
        let t = t.trim();
        if t.is_empty() {
            continue;
        }
        o.push_str(&format!("c {}\t{}\t{}\n", e["tStartMs"].as_i64().unwrap_or(0), e["dDurationMs"].as_i64().unwrap_or(0), t.replace('\t', " ").replace('\n', " ⏎ ")));
    }
    Ok(o)
}

/// Planche de miniatures la plus fine : « s largeur hauteur nombre colonnes lignes intervalle_ms », puis « u adresse »
/// avec $N à remplacer par le numéro de planche (la TV la demande via /v1/img).
pub fn storyboard(id: &str) -> Result<String, String> {
    let (p, _) = player(id)?;
    // direct : « adresse#largeur#hauteur#colonnes#lignes », $M = numéro de planche ; « l 1 » : image n° = segment
    if let Some(spec) = p.sb.strip_prefix("live:") {
        let f: Vec<&str> = spec.split('#').collect();
        if f.len() < 5 {
            return Err("miniatures illisibles".into());
        }
        return Ok(format!("s {} {} 0 {} {} 0\nu {}\nl 1\n", f[1], f[2], f[3], f[4], f[0].replace("$M", "$N")));
    }
    let mut parts = p.sb.split('|');
    let base = parts.next().filter(|b| !b.is_empty()).ok_or("pas de miniatures")?;
    let lv: Vec<&str> = parts.collect();
    // niveau le plus détaillé (le dernier)
    let (l, spec) = lv.iter().enumerate().last().ok_or("pas de miniatures")?;
    let f: Vec<&str> = spec.split('#').collect();
    if f.len() < 8 {
        return Err("miniatures illisibles".into());
    }
    let name = f[6].replace("$M", "$N");
    let url = format!("{}&sigh={}", base.replace("$L", &l.to_string()).replace("$N", &name), f[7]);
    Ok(format!("s {} {} {} {} {} {}\nu {url}\n", f[0], f[1], f[2], f[3], f[4], f[5]))
}

/// Résout à l'avance (URL valables 6 h) : au clic, /v1/play répond depuis le cache.
pub fn prefetch(ids: Vec<String>) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let t = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(id) = ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let _ = thumb(id, 640);
                    let _ = player(id);
                }
            });
        }
    });
    println!("préchargement : {} vidéos résolues en {} ms", ids.len(), t.elapsed().as_millis());
}
