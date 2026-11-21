//! Historique YouTube : ce qui est regardé sur la TV est déclaré à YouTube avec la session web du compte
//! (cookies youtube.com), comme le fait le lecteur web (et `yt-dlp --mark-watched`) :
//! le lecteur WEB authentifié donne les adresses de suivi de la vidéo, qu'on appelle au début puis
//! avec la position (« watchtime »), ce qui ajoute la vidéo à l'historique et y enregistre la progression.
//! Les cookies viennent de la TV à chaque appel (corps de la requête) et ne sont jamais écrits ici :
//! seules les adresses de suivi de la vidéo en cours restent en mémoire.
use crate::yt::agent;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const WEB_VER0: &str = "2.20261118.01.00";

struct Track {
    v: String,
    cpn: String,
    watch: String,
    /// dernière position déclarée (s)
    last: f64,
}

/// TV -> suivi de la vidéo en cours (sans cookies)
static TRACKS: Mutex<Option<HashMap<String, Track>>> = Mutex::new(None);
static WEB_VER: Mutex<Option<(String, Instant)>> = Mutex::new(None);
/// dernier renouvellement de la session web par TV
static ROTATED: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const ROTATE: bool = false;

/// Renouvelle les cookies de session comme le fait le navigateur (accounts.google.com/RotateCookies) :
/// sans cela, __Secure-1PSIDTS finit par expirer. Au plus une fois par heure et par TV ; renvoie
/// « k nom=valeur » par cookie renouvelé (la TV les remplace dans sa copie).
fn rotate(dev: &str, c: &str) -> String {
    // désactivé le 21 nov. 2026 : la session liée le 19 a cessé de fonctionner moins de 20 h après le premier
    // renouvellement (seul __Secure-1PSIDTS était renouvelé). Comme yt-dlp, on laisse la session telle quelle
    // pour mesurer sa durée de vie naturelle.
    if !ROTATE {
        let _ = (dev, c);
        return String::new();
    }
    {
        let mut g = ROTATED.lock().unwrap();
        let m = g.get_or_insert_default();
        if m.get(dev).is_some_and(|t| t.elapsed() < Duration::from_secs(3600)) {
            return String::new();
        }
        m.insert(dev.to_owned(), Instant::now());
    }
    // seulement les cookies de session « 1P » (comme le fait le navigateur pour accounts.google.com)
    let sub: String = ["__Secure-1PSID", "__Secure-1PSIDTS", "__Secure-1PSIDCC", "__Secure-1PAPISID"]
        .iter()
        .filter_map(|k| cookie_val(c, k).map(|v| format!("{k}={v}")))
        .collect::<Vec<_>>()
        .join("; ");
    let r = agent()
        .post("https://accounts.google.com/RotateCookies")
        .header("Cookie", &sub)
        .header("User-Agent", UA)
        .header("Content-Type", "application/json")
        .header("Origin", "https://accounts.google.com")
        .send("[000,\"-0000000000000000000\"]");
    let r = match r {
        Ok(r) => r,
        Err(e) => {
            println!("historique {dev} : renouvellement : {e}");
            return String::new();
        }
    };
    let st = r.status().as_u16();
    let mut o = String::new();
    for h in r.headers().get_all("set-cookie") {
        if let Some(kv) = h.to_str().ok().and_then(|v| v.split(';').next()).map(str::trim).filter(|kv| kv.contains('=') && !kv.contains(['\r', '\n'])) {
            o.push_str(&format!("k {kv}\n"));
        }
    }
    if st == 200 {
        println!("historique {dev} : session renouvelée ({} cookies)", o.lines().count());
    } else {
        println!("historique {dev} : renouvellement refusé (HTTP {st})");
    }
    o
}

/// Version du client web de YouTube (relue une fois par jour).
fn web_ver() -> String {
    if let Some((v, t)) = WEB_VER.lock().unwrap().as_ref() {
        if t.elapsed() < Duration::from_secs(24 * 3600) {
            return v.clone();
        }
    }
    let v = agent()
        .get("https://www.youtube.com/")
        .header("User-Agent", UA)
        .header("Cookie", "SOCS=CAI")
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().with_config().limit(8 << 20).read_to_string().ok())
        .and_then(|s| s.split("\"INNERTUBE_CLIENT_VERSION\":\"").nth(1).and_then(|x| x.split('"').next()).map(str::to_owned))
        .filter(|v| v.starts_with("2.") && v.len() < 24)
        .unwrap_or_else(|| WEB_VER0.to_owned());
    println!("historique : client web {v}");
    *WEB_VER.lock().unwrap() = Some((v.clone(), Instant::now()));
    v
}

/// Valeur d'un cookie de l'en-tête « a=b; c=d ».
fn cookie_val<'a>(c: &'a str, name: &str) -> Option<&'a str> {
    c.split(';').map(str::trim).find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == name).map(|(_, v)| v))
}

/// En-tête d'autorisation du site web : SHA-1(« horodatage SAPISID origine »).
fn auth(c: &str) -> Result<String, String> {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let h = |sid: &str| {
        let d = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{ts} {sid} https://www.youtube.com").as_bytes());
        d.as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>()
    };
    let sap = cookie_val(c, "SAPISID").or_else(|| cookie_val(c, "__Secure-3PAPISID")).ok_or("cookie SAPISID absent : session web incomplète")?;
    let mut a = format!("SAPISIDHASH {ts}_{}", h(sap));
    if let Some(p1) = cookie_val(c, "__Secure-1PAPISID") {
        a.push_str(&format!(" SAPISID1PHASH {ts}_{}", h(p1)));
    }
    if let Some(p3) = cookie_val(c, "__Secure-3PAPISID") {
        a.push_str(&format!(" SAPISID3PHASH {ts}_{}", h(p3)));
    }
    Ok(a)
}

fn clean(c: &str) -> Result<String, String> {
    let c = c.trim().trim_start_matches("Cookie:").trim();
    if c.len() < 20 || c.len() > 16000 || c.contains(['\r', '\n']) {
        return Err("session web invalide".into());
    }
    Ok(c.to_owned())
}

fn innertube(ep: &str, c: &str, body: Value) -> Result<Value, String> {
    let ver = web_ver();
    let mut body = body;
    body["context"] = json!({"client": {"clientName": "WEB", "clientVersion": ver, "hl": "fr", "gl": "FR"}});
    let mut r = agent()
        .post(&format!("https://www.youtube.com/youtubei/v1/{ep}?prettyPrint=false"))
        .header("Cookie", c)
        .header("Authorization", &auth(c)?)
        .header("User-Agent", UA)
        .header("Content-Type", "application/json")
        .header("Origin", "https://www.youtube.com")
        .header("X-Origin", "https://www.youtube.com")
        .header("X-Goog-AuthUser", "0")
        .header("X-Youtube-Client-Name", "1")
        .header("X-Youtube-Client-Version", &ver)
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    if st != 200 {
        return Err(format!("{ep} : HTTP {st}"));
    }
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn logged_out(v: &Value) -> bool {
    v["responseContext"]["mainAppWebResponseContext"]["loggedOut"].as_bool() == Some(true)
}

/// Première valeur « simpleText » sous une clé donnée (recherche récursive).
fn find_text(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Object(m) => {
            if let Some(x) = m.get(key) {
                if let Some(t) = x["simpleText"].as_str().or_else(|| x["runs"][0]["text"].as_str()) {
                    return Some(t.to_owned());
                }
            }
            m.values().find_map(|x| find_text(x, key))
        }
        Value::Array(a) => a.iter().find_map(|x| find_text(x, key)),
        _ => None,
    }
}

/// Vérifie la session web : nom du compte (« n Nom »).
pub fn check(dev: &str, c: &str) -> Result<String, String> {
    let c = clean(c)?;
    let v = innertube("account/account_menu", &c, json!({}))?;
    if logged_out(&v) {
        return Err("session web non connectée (cookies expirés ou incomplets)".into());
    }
    let n = find_text(&v, "accountName").ok_or("compte introuvable dans la session web")?;
    let h = find_text(&v, "channelHandle").unwrap_or_default();
    println!("historique : session web de « {n} » vérifiée");
    let k = if dev.is_empty() { String::new() } else { rotate(dev, &c) };
    Ok(format!("n {n}\nh {h}\n{k}"))
}

fn cpn() -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 | 1;
    (0..16)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            A[(x & 63) as usize] as char
        })
        .collect()
}

fn ping(url: &str, c: &str) -> Result<(), String> {
    let r = agent().get(url).header("Cookie", c).header("User-Agent", UA).header("Origin", "https://www.youtube.com").call().map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    if st >= 400 { Err(format!("suivi : HTTP {st}")) } else { Ok(()) }
}

/// Lecture sur la TV : au premier appel pour une vidéo, déclaration du visionnage (historique) ;
/// ensuite, temps regardé jusqu'à `t` (s) pour une vidéo de `d` s (reprise sur les autres appareils).
pub fn report(dev: &str, c: &str, v: &str, t: f64, d: f64, paused: bool) -> Result<String, String> {
    let c = clean(c)?;
    let known = TRACKS.lock().unwrap().get_or_insert_default().get(dev).is_some_and(|x| x.v == v);
    if !known {
        let p = innertube(
            "player",
            &c,
            json!({"videoId": v, "racyCheckOk": true, "contentCheckOk": true, "playbackContext": {"contentPlaybackContext": {"html5Preference": "HTML5_PREF_WANTS"}}}),
        )?;
        if logged_out(&p) {
            return Err("session web non connectée (cookies expirés)".into());
        }
        let pt = &p["playbackTracking"];
        let (pb, wt) = (pt["videostatsPlaybackUrl"]["baseUrl"].as_str(), pt["videostatsWatchtimeUrl"]["baseUrl"].as_str());
        let (Some(pb), Some(wt)) = (pb, wt) else {
            return Err(format!("pas d'adresse de suivi ({})", p["playabilityStatus"]["status"].as_str().unwrap_or("?")));
        };
        let cpn = cpn();
        ping(&format!("{pb}&ver=2&cpn={cpn}&cmt={t:.3}&el=detailpage"), &c)?;
        println!("historique {dev} : {v} ajoutée à l'historique");
        let mut g = TRACKS.lock().unwrap();
        let m = g.get_or_insert_default();
        if m.len() > 200 {
            m.clear();
        }
        m.insert(dev.to_owned(), Track { v: v.to_owned(), cpn, watch: wt.to_owned(), last: t });
    }
    let (url, st) = {
        let mut g = TRACKS.lock().unwrap();
        let tr = g.get_or_insert_default().get_mut(dev).ok_or("suivi perdu")?;
        let st = tr.last.min(t);
        tr.last = t;
        (
            format!(
                "{}&ver=2&cpn={}&cmt={t:.3}&st={st:.3}&et={t:.3}&len={d:.3}&state={}&el=detailpage&volume=100&muted=0",
                tr.watch,
                tr.cpn,
                if paused { "paused" } else { "playing" }
            ),
            st,
        )
    };
    ping(&url, &c)?;
    let k = rotate(dev, &c);
    println!("historique {dev} : {v} temps regardé {st:.0} → {t:.0} s / {d:.0} s{}", if paused { " (pause)" } else { "" });
    Ok(format!("ok\n{k}"))
}
