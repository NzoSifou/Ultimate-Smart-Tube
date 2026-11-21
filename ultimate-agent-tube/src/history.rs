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
    body["context"] = json!({"client": {"clientName": "WEB", "clientVersion": ver, "hl": "fr", "gl": "FR", "timeZone": "Europe/Paris", "utcOffsetMinutes": paris_offset(unix_now()) / 60}});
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

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

/// Jours depuis le 1er janvier 1970 pour une date du calendrier (algorithme de H. Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// Décalage de l'heure de Paris (s) : heure d'été du dernier dimanche de mars au dernier dimanche d'octobre (1 h UTC).
fn paris_offset(t: i64) -> i64 {
    let (y, _, _) = civil_from_days(t.div_euclid(86400));
    let last_sun = |m: i64| {
        let d = days_from_civil(y, m, 31);
        d - (d + 4).rem_euclid(7)
    };
    let (a, b) = (last_sun(3) * 86400 + 3600, last_sun(10) * 86400 + 3600);
    if (a..b).contains(&t) { 7200 } else { 3600 }
}

const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const JOURS: [&str; 7] = ["Jeudi", "Vendredi", "Samedi", "Dimanche", "Lundi", "Mardi", "Mercredi"];

/// Jour (jours depuis 1970) d'un en-tête de l'historique (« Aujourd'hui », « Hier », « jeudi », « 14 nov. », « 31 déc. 2025 »,
/// ou l'équivalent anglais), relativement à aujourd'hui.
fn header_day(h: &str, today: i64) -> Option<i64> {
    let s: String = h.to_lowercase().chars().map(|c| match c {
        'é' | 'è' | 'ê' => 'e',
        'û' | 'ù' => 'u',
        'ô' => 'o',
        'î' => 'i',
        '\u{a0}' | '\u{202f}' | ',' | '.' => ' ',
        c => c,
    }).collect();
    let s = s.trim();
    if s.starts_with("aujourd") || s == "today" {
        return Some(today);
    }
    if s == "hier" || s == "yesterday" {
        return Some(today - 1);
    }
    let wd = ["jeudi", "vendredi", "samedi", "dimanche", "lundi", "mardi", "mercredi"];
    let wd_en = ["thursday", "friday", "saturday", "sunday", "monday", "tuesday", "wednesday"];
    if let Some(i) = wd.iter().position(|w| *w == s).or_else(|| wd_en.iter().position(|w| *w == s)) {
        let mut k = (today.rem_euclid(7) - i as i64).rem_euclid(7);
        if k < 2 {
            k += 7;
        }
        return Some(today - k);
    }
    const MP: [(&str, i64); 22] = [
        ("janv", 1), ("jan", 1), ("fevr", 2), ("fev", 2), ("feb", 2), ("mars", 3), ("mar", 3), ("avr", 4), ("apr", 4), ("mai", 5), ("may", 5),
        ("juin", 6), ("jun", 6), ("juil", 7), ("jul", 7), ("aout", 8), ("aug", 8), ("sep", 9), ("oct", 10), ("nov", 11), ("dec", 12), ("déc", 12),
    ];
    let (mut d, mut m, mut y) = (None, None, None);
    for w in s.split_whitespace() {
        let n = w.trim_end_matches("er");
        if let Ok(x) = n.parse::<i64>() {
            if x >= 1000 { y = Some(x) } else if (1..=31).contains(&x) { d = Some(x) }
        } else if m.is_none() {
            m = MP.iter().find(|(p, _)| w.starts_with(p)).map(|x| x.1);
        }
    }
    let (d, m) = (d?, m?);
    let (ty, _, _) = civil_from_days(today);
    let mut day = days_from_civil(y.unwrap_or(ty), m, d);
    if y.is_none() && day > today {
        day = days_from_civil(ty - 1, m, d);
    }
    Some(day)
}

/// Libellé d'un jour de l'historique : Aujourd'hui, Hier, le nom du jour sur la semaine, puis « 14 novembre »
/// (« 1er janvier »), avec l'année quand ce n'est pas l'année en cours (« 31 décembre 2025 »).
fn day_label(day: i64, today: i64) -> String {
    match today - day {
        0 => "Aujourd'hui".into(),
        1 => "Hier".into(),
        2..=6 => JOURS[day.rem_euclid(7) as usize].into(),
        _ => {
            let (y, m, d) = civil_from_days(day);
            let (ty, _, _) = civil_from_days(today);
            let dd = if d == 1 { "1er".to_owned() } else { d.to_string() };
            if y == ty { format!("{dd} {}", MOIS[m as usize - 1]) } else { format!("{dd} {} {y}", MOIS[m as usize - 1]) }
        }
    }
}

/// Historique du compte par jour (session web) : « T Historique », une rangée par jour (« r TAB libellé » + cartes,
/// la plus récente à gauche), « C jeton » s'il y a une suite. `q` : recherche dans l'historique ; `cont` : page suivante.
pub fn page(dev: &str, c: &str, q: &str, cont: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let c = clean(c)?;
    let mut body = if !cont.is_empty() {
        json!({"continuation": cont})
    } else {
        json!({"browseId": "FEhistory"})
    };
    if !q.is_empty() && cont.is_empty() {
        body["query"] = json!(q);
    }
    let v = innertube("browse", &c, body)?;
    if logged_out(&v) {
        return Err("session web non connectée (cookies expirés)".into());
    }
    let (mut days, mut next) = crate::home::web_history(&v);
    // au premier affichage, assez de jours pour remplir l'écran et anticiper le défilement
    let mut pages = 1;
    while cont.is_empty() && pages < 3 && days.len() < 8 {
        let Some(t) = next.take() else { break };
        let Ok(v2) = innertube("browse", &c, json!({"continuation": t})) else { break };
        let (d2, n2) = crate::home::web_history(&v2);
        for (h, tl) in d2 {
            match days.last_mut() {
                Some(d) if d.0 == h => d.1.extend(tl),
                _ => days.push((h, tl)),
            }
        }
        next = n2;
        pages += 1;
    }
    let now = unix_now();
    let today = (now + paris_offset(now)).div_euclid(86400);
    let heads: Vec<String> = days.iter().map(|d| d.0.clone()).collect();
    let mut rows: Vec<(String, Vec<crate::home::Tile>)> = Vec::new();
    for (h, tl) in days {
        let l = header_day(&h, today).map(|d| day_label(d, today)).unwrap_or(h);
        match rows.last_mut() {
            Some(r) if r.0 == l => r.1.extend(tl),
            _ => rows.push((l, tl)),
        }
    }
    let mut o = String::with_capacity(64 << 10);
    if cont.is_empty() {
        o.push_str("T Historique\n");
    }
    let n = crate::home::rows_text(rows, &mut o);
    if let Some(t) = next.filter(|t| t.len() < 4000 && !t.contains(['\n', '\r', '\t'])) {
        o.push_str(&format!("C {t}\n"));
    }
    println!(
        "historique {dev}{} : {pages} page(s), {n} vidéos, jours {} en {} ms",
        if q.is_empty() { String::new() } else { format!(" (recherche « {q} »)") },
        heads.join(" | "),
        t0.elapsed().as_millis()
    );
    Ok(o)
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn libelles() {
        let t = days_from_civil(2026, 11, 21);
        let l = |h: &str| day_label(header_day(h, t).unwrap(), t);
        assert_eq!(JOURS[t.rem_euclid(7) as usize], "Samedi");
        assert_eq!(l("Aujourd'hui"), "Aujourd'hui");
        assert_eq!(l("Hier"), "Hier");
        assert_eq!(l("jeudi"), "Jeudi");
        assert_eq!(l("dimanche"), "Dimanche");
        assert_eq!(day_label(t - 7, t), "14 novembre");
        assert_eq!(l("14 nov."), "14 novembre");
        assert_eq!(l("1 janv."), "1er janvier");
        assert_eq!(l("31 déc. 2025"), "31 décembre 2025");
        assert_eq!(l("24 nov. 2025"), "24 novembre 2025");
        assert_eq!(l("Nov 24, 2025"), "24 novembre 2025");
        assert_eq!(l("15 déc."), "15 décembre 2025");
        assert_eq!(paris_offset(days_from_civil(2026, 7, 1) * 86400), 7200);
        assert_eq!(paris_offset(t * 86400), 3600);
    }
}
