//! Historique YouTube : ce qui est regardé sur la TV est déclaré à YouTube avec la session web du compte
//! (cookies youtube.com), comme le fait le lecteur web (et `yt-dlp --mark-watched`) :
//! le lecteur WEB authentifié donne les adresses de suivi de la vidéo, qu'on appelle au début puis
//! avec la position (« watchtime »), ce qui ajoute la vidéo à l'historique et y enregistre la progression.
//! La session est liée depuis la page du serveur (voir link.rs) et gardée par compte (data/web_<compte>.txt,
//! lisible par le serveur seul), renouvelée toutes les 9 min, TV allumée ou non, pour que la session ne meure pas.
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
    /// dernière position déclarée (s)
    last: f64,
    /// paramètres de la réponse « player » repris tels quels : cl, docid, ei, plid, of, vm
    ids: String,
    /// début de la lecture (« rt » : secondes écoulées depuis), et « rt » de l'envoi précédent
    t0: Instant,
    rti: f64,
    /// envois de temps regardé faits (cadence 10, 20, 30 s puis 40 s pour « rtn »)
    n: u32,
}

/// Paramètres d'une adresse de suivi de la réponse « player » que le lecteur web renvoie tels quels.
fn track_ids(url: &str) -> String {
    let q = url.split_once('?').map_or("", |x| x.1);
    let get = |k: &str| q.split('&').find(|kv| kv.split('=').next() == Some(k)).map(|kv| format!("&{kv}")).unwrap_or_default();
    ["cl", "docid", "ei", "plid", "of", "vm"].iter().map(|k| get(k)).collect()
}

/// Configuration de la page web pour le compte (ytcfg) : jeton anti-falsification (« session_token » des envois),
/// jeton d'identité, visiteur, version du client. Gardée 30 min par session.
#[derive(Clone)]
struct WebCfg {
    xsrf: String,
    id_token: String,
    visitor: String,
    ver: String,
    dsid: String,
}

static WCFG: Mutex<Option<HashMap<String, (Instant, WebCfg)>>> = Mutex::new(None);

fn web_cfg(c: &str) -> Result<WebCfg, String> {
    let key = cookie_val(c, "SAPISID").unwrap_or("").to_owned();
    if let Some((t, w)) = WCFG.lock().unwrap().get_or_insert_default().get(&key) {
        if t.elapsed() < Duration::from_secs(1800) {
            return Ok(w.clone());
        }
    }
    let s = agent()
        .get("https://www.youtube.com/")
        .header("Cookie", c)
        .header("User-Agent", UA)
        .header("Accept-Language", "fr-FR,fr;q=0.9")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(8 << 20)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let get = |k: &str| {
        s.split(&format!("\"{k}\":\"")).nth(1).and_then(|x| x.split('"').next()).unwrap_or("").replace("\\u003d", "=").replace("\\u0026", "&")
    };
    let w = WebCfg { xsrf: get("XSRF_TOKEN"), id_token: get("ID_TOKEN"), visitor: get("VISITOR_DATA"), ver: get("INNERTUBE_CLIENT_VERSION"), dsid: get("DATASYNC_ID").split("||").next().unwrap_or("").to_owned() };
    if w.xsrf.is_empty() {
        return Err("jeton de la page web introuvable".into());
    }
    let w = if w.ver.is_empty() { WebCfg { ver: web_ver(), ..w } } else { w };
    WCFG.lock().unwrap().get_or_insert_default().insert(key, (Instant::now(), w.clone()));
    Ok(w)
}

/// Envoi de suivi comme le lecteur web : POST, « session_token » dans le corps, en-têtes du client web.
fn post_ping(url: &str, c: &str, w: &WebCfg, v: &str) -> Result<(), String> {
    let mut r = agent()
        .post(url)
        .header("Cookie", c)
        .header("User-Agent", UA)
        .header("Origin", "https://www.youtube.com")
        .header("Referer", &format!("https://www.youtube.com/watch?v={v}"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("X-Goog-AuthUser", "0")
        .header("X-Goog-Visitor-Id", &w.visitor)
        .header("X-Youtube-Client-Name", "1")
        .header("X-Youtube-Client-Version", &w.ver);
    if !w.id_token.is_empty() {
        r = r.header("X-Youtube-Identity-Token", &w.id_token);
    }
    let body = format!("session_token={}", w.xsrf.replace('%', "%25").replace('=', "%3D").replace('+', "%2B").replace('/', "%2F").replace('&', "%26"));
    let r = r.send(body).map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    if st >= 400 { Err(format!("suivi : HTTP {st}")) } else { Ok(()) }
}

/// Paramètres communs des envois (ordre et valeurs du lecteur web Chrome/Windows, relevés dans un export HAR).
fn common(cpn: &str, cmt: f64, rt: f64, ver: &str) -> String {
    let lact = ((rt * 1000.0) as u64 % 9000).max(40);
    let _ = ver;
    format!("ns=yt&el=detailpage&cpn={cpn}&ver=2&cmt={cmt:.3}&fmt=398&fs=0&rt={rt:.3}&euri=&lact={lact}")
}

/// TV -> suivi de la vidéo en cours (sans cookies)
static TRACKS: Mutex<Option<HashMap<String, Track>>> = Mutex::new(None);
static WEB_VER: Mutex<Option<(String, Instant)>> = Mutex::new(None);
/// Sessions web tenues par le serveur, une par compte (toutes les TV du compte s'en servent) :
/// renouvelées en continu, gardées dans data/web_<compte>.txt.
struct Jar {
    c: String,
    /// dernier renouvellement tenté
    at: Option<Instant>,
    /// échecs de suite (le renouvellement espace ses essais)
    fails: u32,
    /// intervalle conseillé par YouTube pour le prochain renouvellement
    every: Duration,
    /// dernière vérification « encore connectée ? »
    checked: Option<Instant>,
}
static JARS: Mutex<Option<HashMap<String, Jar>>> = Mutex::new(None);
/// Intervalle de renouvellement (le navigateur le fait toutes les quelques minutes ; __Secure-*PSIDTS vit peu).
const EVERY: Duration = Duration::from_secs(600);

/// Nom de fichier sûr pour un identifiant de compte.
fn safe(k: &str) -> String {
    k.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(80).collect()
}

fn jar_path(k: &str) -> String {
    format!("data/web_{}.txt", safe(k))
}

fn save_jar(k: &str, c: &str) {
    let _ = std::fs::create_dir_all("data");
    let p = jar_path(k);
    if std::fs::write(format!("{p}.tmp"), c).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(format!("{p}.tmp"), std::fs::Permissions::from_mode(0o600));
        }
        let _ = std::fs::rename(format!("{p}.tmp"), p);
    }
}

fn jar_get(k: &str) -> Option<String> {
    let mut g = JARS.lock().unwrap();
    let m = g.get_or_insert_default();
    if !m.contains_key(k) {
        let c = std::fs::read_to_string(jar_path(k)).ok().filter(|c| c.contains("SAPISID"))?;
        m.insert(k.to_owned(), Jar { c: c.trim().to_owned(), at: Some(Instant::now()), fails: 0, every: EVERY, checked: None });
    }
    m.get(k).map(|j| j.c.clone())
}

/// Compte de la TV (clé de sa session web).
fn key(dev: &str) -> Result<String, String> {
    crate::acct::account_of(dev).map(|a| safe(&a.id)).ok_or_else(|| "TV non connectée à un compte".to_owned())
}

/// Session web du compte de la TV (la TV n'envoie plus de cookies : le serveur est la seule source).
fn session(dev: &str, _body: &str) -> Result<String, String> {
    jar_get(&key(dev)?).ok_or_else(|| "aucune session web liée".to_owned())
}

/// Nouvelle session pour un compte (page de liaison) : vérifiée auprès de YouTube, puis gardée et renouvelée.
pub fn link(acct: &str, c: &str) -> Result<String, String> {
    let c = clean(c)?;
    let v = innertube("account/account_menu", &c, json!({}))?;
    if logged_out(&v) {
        return Err("Ces cookies ne sont pas ceux d'une session connectée (expirés, ou fenêtre fermée après déconnexion).".into());
    }
    let n = find_text(&v, "accountName").ok_or("Compte introuvable dans cette session.")?;
    same_account(acct, &c, &n)?;
    let k = safe(acct);
    save_jar(&k, &c);
    // session toute neuve : le navigateur vient de la renouveler, YouTube refuse (429) une rotation trop proche
    JARS.lock().unwrap().get_or_insert_default().insert(k, Jar { c, at: Some(Instant::now()), fails: 0, every: EVERY, checked: Some(Instant::now()) });
    Ok(n)
}

/// La session web doit être celle du compte Google de la TV : même e-mail ; sinon la chaîne de la TV parmi celles
/// du compte de la session ; sinon même nom. Refusée en cas de différence (rien n'est enregistré).
fn same_account(acct: &str, c: &str, web_name: &str) -> Result<(), String> {
    let Some(a) = crate::acct::accounts().into_iter().find(|a| a.id == acct) else { return Ok(()) };
    let tv = crate::home::account_ids(&a).unwrap_or_default();
    let web = innertube("account/accounts_list", c, json!({})).map(|v| ids_of(&v)).unwrap_or_default();
    println!(
        "liaison web : vérification du compte — TV {} ({} chaîne(s)), session {} ({} chaîne(s), « {web_name} »)",
        tv.email.as_deref().map(mask).unwrap_or("sans e-mail".into()),
        tv.chans.len(),
        web.email.as_deref().map(mask).unwrap_or("sans e-mail".into()),
        web.chans.len()
    );
    let differ = |w: &str, t: &str| Err(format!("Ce n'est pas le compte de la TV : vous êtes connecté avec {w}, la TV utilise {t}. Reconnectez-vous avec le compte de la TV."));
    if let (Some(t), Some(w)) = (&tv.email, &web.email) {
        return if t.eq_ignore_ascii_case(w) { Ok(()) } else { differ(w, t) };
    }
    if !web.chans.is_empty() && a.id.starts_with("UC") {
        return if web.chans.contains(&a.id) { Ok(()) } else { differ(&format!("« {web_name} »"), &format!("« {} »", a.name)) };
    }
    let n = |s: &str| s.trim().to_lowercase();
    if !a.name.is_empty() && n(web_name) != n(&a.name) && web.name.as_deref().map(n) != Some(n(&a.name)) {
        return differ(&format!("« {web_name} »"), &format!("« {} »", a.name));
    }
    Ok(())
}

/// Session venue de l'instance Ultimate Firefox : le navigateur la renouvelle lui-même (onglet YouTube ouvert)
/// et le pont en envoie la copie à jour ; le serveur ne la renouvelle pas (deux renouvellements se gêneraient).
pub fn mark_ff(acct: &str, on: bool) {
    let p = format!("data/web_{}.ff", safe(acct));
    if on {
        let _ = std::fs::write(p, "");
    } else {
        let _ = std::fs::remove_file(p);
    }
}

fn is_ff(k: &str) -> bool {
    std::path::Path::new(&format!("data/web_{}.ff", safe(k))).exists()
}

/// Oublie la session web du compte de la TV.
pub fn forget(dev: &str) -> Result<String, String> {
    forget_account(&key(dev)?);
    Ok("ok\n".into())
}

/// Oublie la session web d'un compte (aussi quand le compte n'est plus sur aucune TV).
pub fn forget_account(acct: &str) {
    let k = safe(acct);
    let had = JARS.lock().unwrap().get_or_insert_default().remove(&k).is_some() | std::fs::remove_file(jar_path(&k)).is_ok();
    mark_ff(&k, false);
    if had {
        println!("historique : session web du compte {k} oubliée");
    }
}

/// Remplace / ajoute des cookies « nom=valeur » dans un en-tête Cookie.
fn merge(c: &str, kvs: &[String]) -> String {
    let mut v: Vec<(String, String)> =
        c.split(';').map(str::trim).filter_map(|kv| kv.split_once('=')).map(|(k, x)| (k.to_owned(), x.to_owned())).collect();
    for kv in kvs {
        let Some((k, x)) = kv.split_once('=') else { continue };
        match v.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1 = x.to_owned(),
            None => v.push((k.to_owned(), x.to_owned())),
        }
    }
    v.into_iter().map(|(k, x)| format!("{k}={x}")).collect::<Vec<_>>().join("; ")
}

/// Cookies posés par une réponse (« nom=valeur », sans les suppressions).
fn set_cookies(r: &ureq::http::Response<ureq::Body>) -> Vec<String> {
    r.headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|h| h.to_str().ok())
        .filter(|h| !h.to_ascii_lowercase().contains("max-age=0") && !h.contains("1970"))
        .filter_map(|h| h.split(';').next())
        .map(str::trim)
        .filter(|kv| kv.contains('=') && !kv.contains(['\r', '\n']))
        .map(str::to_owned)
        .collect()
}

/// Renouvelle la session exactement comme le navigateur sur youtube.com : la page charge le cadre
/// accounts.youtube.com/RotateCookiesPage, qui contient un jeton à usage unique (init('<jeton>', m, o, l)) ;
/// le cadre l'envoie à /RotateCookies (corps [m, "<jeton>", o, l]), qui renvoie les nouveaux cookies
/// (__Secure-1PSIDTS / 3PSIDTS quand ils arrivent à échéance, SIDCC à chaque fois) et l'intervalle conseillé.
/// Avant le 22 nov., on envoyait un corps factice ([000,"-0000000000000000000"]) : YouTube ne renvoyait alors
/// que SIDCC, jamais PSIDTS, et la session mourait au bout de ~5 h.
fn rotate(k: &str) {
    let Some(c) = jar_get(k) else { return };
    if let Some(j) = JARS.lock().unwrap().get_or_insert_default().get_mut(k) {
        j.at = Some(Instant::now());
    }
    let mut kvs: Vec<String> = Vec::new();
    // 1. le cadre, avec ses cookies (comme un navigateur connecté)
    let page = agent()
        .get("https://accounts.youtube.com/RotateCookiesPage?origin=https%3A%2F%2Fwww.youtube.com&yt_pid=1")
        .header("Cookie", &c)
        .header("User-Agent", UA)
        .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .header("Accept-Language", "fr-FR,fr;q=0.9")
        .header("Referer", "https://www.youtube.com/")
        .header("Sec-Fetch-Dest", "iframe")
        .header("Sec-Fetch-Mode", "navigate")
        .header("Sec-Fetch-Site", "same-site")
        .call();
    let (pst, html) = match page {
        Ok(mut r) => {
            kvs.extend(set_cookies(&r));
            let st = r.status().as_u16();
            (st, r.body_mut().with_config().limit(1 << 20).read_to_string().unwrap_or_default())
        }
        Err(e) => (0, e.to_string()),
    };
    // init('-3614468034866697709', 1, 0, 0) : jeton, puis jusqu'à trois nombres (0 = null)
    let body = html.find("init('").and_then(|i| {
        let rest = &html[i + 6..];
        let end = rest.find('\'')?;
        let tok = &rest[..end];
        if tok.is_empty() || !tok.trim_start_matches('-').bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let args = rest[end + 1..].split(')').next().unwrap_or("");
        let nums: Vec<String> = args
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .take(3)
            .map(|x| if x.parse::<f64>().ok().is_none_or(|v| v == 0.0) { "null".to_owned() } else { x.to_owned() })
            .collect();
        let n = |i: usize| nums.get(i).cloned().unwrap_or_else(|| "null".into());
        Some(format!("[{},\"{tok}\",{},{}]", n(0), n(1), n(2)))
    });
    let Some(body) = body else {
        let mut g = JARS.lock().unwrap();
        if let Some(j) = g.get_or_insert_default().get_mut(k) {
            j.fails += 1;
            println!("historique {k} : renouvellement impossible, jeton absent de RotateCookiesPage (HTTP {pst}) — échec n° {}", j.fails);
        }
        return;
    };
    // 2. l'envoi du jeton, avec les cookies éventuellement reçus du cadre
    let c2 = merge(&c, &kvs);
    let r = agent()
        .post("https://accounts.youtube.com/RotateCookies")
        .header("Cookie", &c2)
        .header("User-Agent", UA)
        .header("Accept", "*/*")
        .header("Accept-Language", "fr-FR,fr;q=0.9")
        .header("Content-Type", "application/json")
        .header("Origin", "https://accounts.youtube.com")
        .header("Referer", "https://accounts.youtube.com/RotateCookiesPage?origin=https%3A%2F%2Fwww.youtube.com&yt_pid=1")
        .header("Sec-Fetch-Dest", "empty")
        .header("Sec-Fetch-Mode", "cors")
        .header("Sec-Fetch-Site", "same-origin")
        .send(&body);
    let (st, every) = match r {
        Ok(mut r) => {
            kvs.extend(set_cookies(&r));
            let st = r.status().as_u16();
            // « )]}' [["identity.hfcr",600],…] » : intervalle conseillé (s)
            let t = r.body_mut().read_to_string().unwrap_or_default();
            let every = t
                .split("identity.hfcr\",")
                .nth(1)
                .and_then(|x| x.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|x| x.parse::<u64>().ok())
                .map(|x| x.clamp(60, 3600));
            (st, every)
        }
        Err(e) => {
            kvs.push(format!("({e})"));
            (0, None)
        }
    };
    let names: Vec<&str> = kvs.iter().map(|kv| kv.split('=').next().unwrap_or("")).collect();
    let psidts = names.iter().any(|n| n.contains("PSIDTS"));
    let mut g = JARS.lock().unwrap();
    let Some(j) = g.get_or_insert_default().get_mut(k) else { return };
    if st == 200 {
        j.c = merge(&j.c, &kvs);
        j.fails = 0;
        j.every = every.map(Duration::from_secs).unwrap_or(EVERY);
        save_jar(k, &j.c);
        println!(
            "historique {k} : session web renouvelée{} ({}), suivant dans {} s",
            if psidts { " avec un nouveau PSIDTS" } else { "" },
            names.join(", "),
            j.every.as_secs()
        );
    } else {
        j.fails += 1;
        println!("historique {k} : renouvellement refusé (HTTP {st}, {}) — échec n° {}", names.join(", "), j.fails);
    }
}

/// Session encore connectée ? (une fois par heure, pour savoir quand et pourquoi elle meurt)
fn alive(k: &str) {
    let Some(c) = jar_get(k) else { return };
    match innertube("account/account_menu", &c, json!({})) {
        Ok(v) if !logged_out(&v) => {}
        Ok(_) => println!("historique {k} : SESSION WEB EXPIRÉE (YouTube la voit déconnectée)"),
        Err(e) => println!("historique {k} : vérification de la session impossible : {e}"),
    }
}

/// Garde les sessions web en vie, TV allumée ou non : renouvellement à l'intervalle conseillé par YouTube
/// (600 s ; après des échecs, intervalle × nombre d'échecs, au plus une fois par heure).
pub fn keeper() {
    for e in std::fs::read_dir("data").into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if let Some(k) = n.strip_prefix("web_").and_then(|x| x.strip_suffix(".txt")) {
            // ancien rangement par TV (21 nov.) : déplacé vers le compte de la TV
            let k = match crate::acct::account_of(k) {
                Some(a) if !std::path::Path::new(&jar_path(&a.id)).exists() => {
                    let _ = std::fs::rename(e.path(), jar_path(&a.id));
                    println!("historique : session web de la TV {k} rangée sous le compte « {} »", a.name);
                    safe(&a.id)
                }
                _ => k.to_owned(),
            };
            let _ = jar_get(&k);
        }
    }
    loop {
        let due: Vec<String> = JARS
            .lock()
            .unwrap()
            .get_or_insert_default()
            .iter()
            .filter(|(k, j)| !is_ff(k) && j.at.is_none_or(|t| t.elapsed() >= (j.every * j.fails.max(1)).min(Duration::from_secs(3600))))
            .map(|(d, _)| d.clone())
            .collect();
        for d in due {
            rotate(&d);
        }
        let check: Vec<String> = {
            let mut g = JARS.lock().unwrap();
            g.get_or_insert_default()
                .iter_mut()
                .filter(|(_, j)| j.checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(3600)))
                .map(|(k, j)| {
                    j.checked = Some(Instant::now());
                    k.clone()
                })
                .collect()
        };
        for k in check {
            alive(&k);
        }
        std::thread::sleep(Duration::from_secs(30));
    }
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

/// TEMPORAIRE : statut de lecture « player » pour une session web, avec ou sans visitorData.
pub fn dbg_player(dev: &str, c: &str, v: &str) -> Result<String, String> {
    let c = session(dev, c)?;
    let b = innertube("browse", &c, json!({"browseId": "FEhistory"}))?;
    let vd = b["responseContext"]["visitorData"].as_str().unwrap_or("").to_owned();
    let mut o = format!("visitorData {}\n", vd.len());
    for (k, cl) in [("WEB", ""), ("MWEB", "MWEB|2.20261120.01.00"), ("EMBED", "WEB_EMBEDDED_PLAYER|1.20261120.01.00"), ("TV", "TVHTML5|7.20261123.19.00"), ("AU1", "@1"), ("AU2", "@2")] {
        let mut body = json!({"videoId": v, "racyCheckOk": true, "contentCheckOk": true, "playbackContext": {"contentPlaybackContext": {"html5Preference": "HTML5_PREF_WANTS"}}});
        body["__vd"] = json!(vd);
        if let Some(au) = cl.strip_prefix('@') {
            body["__au"] = json!(au);
        } else if !cl.is_empty() {
            body["__cl"] = json!(cl);
        }
        let p = innertube("player", &c, body)?;
        let ps = &p["playabilityStatus"];
        o.push_str(&format!("{k} : {} {} tracking={}\n", ps["status"], ps["reason"], p["playbackTracking"]["videostatsPlaybackUrl"]["baseUrl"].is_string()));
    }
    Ok(o)
}

fn innertube(ep: &str, c: &str, body: Value) -> Result<Value, String> {
    let ver = web_ver();
    let mut body = body;
    let vd = body.get("__vd").and_then(|x| x.as_str()).map(str::to_owned);
    let au = body.get("__au").and_then(|x| x.as_str()).unwrap_or("0").to_owned();
    if let Some(m) = body.as_object_mut() {
        m.remove("__au");
    }
    if let Some(m) = body.as_object_mut() {
        m.remove("__vd");
    }
    body["context"] = json!({"client": {"clientName": "WEB", "clientVersion": ver, "hl": "fr", "gl": "FR", "timeZone": "Europe/Paris", "utcOffsetMinutes": paris_offset(unix_now()) / 60}});
    if let Some(vd) = vd {
        body["context"]["client"]["visitorData"] = json!(vd);
    }
    if let Some((n, cv)) = body.get("__cl").and_then(|x| x.as_str()).and_then(|x| x.split_once('|')).map(|(a, b)| (a.to_owned(), b.to_owned())) {
        body["context"]["client"]["clientName"] = json!(n);
        body["context"]["client"]["clientVersion"] = json!(cv);
        if let Some(m) = body.as_object_mut() {
            m.remove("__cl");
        }
    }
    let mut r = agent()
        .post(&format!("https://www.youtube.com/youtubei/v1/{ep}?prettyPrint=false"))
        .header("Cookie", c)
        .header("Authorization", &auth(c)?)
        .header("User-Agent", UA)
        .header("Content-Type", "application/json")
        .header("Origin", "https://www.youtube.com")
        .header("X-Origin", "https://www.youtube.com")
        .header("X-Goog-AuthUser", &au)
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

/// Identité d'un compte Google vue par YouTube (account/accounts_list) : e-mail et nom du compte Google (en-tête
/// « googleAccountHeaderRenderer »), et ses chaînes (identifiants UC…), pour vérifier qu'une session web est bien
/// celle du compte de la TV.
#[derive(Default, Debug, Clone)]
pub struct Ids {
    pub email: Option<String>,
    pub name: Option<String>,
    pub chans: Vec<String>,
    /// identifiant Google (obfuscatedGaiaId) du compte sélectionné
    pub gaia: Option<String>,
    /// @identifiant de la chaîne
    pub handle: Option<String>,
    /// photo du compte Google (compte sans chaîne YouTube : avatar de « Qui regarde ? »)
    pub photo: Option<String>,
}

pub fn ids_of(v: &Value) -> Ids {
    fn txt(x: &Value) -> Option<String> {
        x.as_str().or_else(|| x["simpleText"].as_str()).or_else(|| x["runs"][0]["text"].as_str()).map(str::to_owned)
    }
    fn walk(v: &Value, o: &mut Ids) {
        match v {
            Value::Object(m) => {
                if let Some(h) = m.get("googleAccountHeaderRenderer") {
                    if o.email.is_none() {
                        o.email = txt(&h["email"]).filter(|e| e.contains('@'));
                    }
                    if o.name.is_none() {
                        o.name = txt(&h["name"]);
                    }
                }
                if o.gaia.is_none() {
                    o.gaia = m.get("obfuscatedGaiaId").and_then(|x| x.as_str()).filter(|g| !g.is_empty() && g.chars().all(|c| c.is_ascii_alphanumeric())).map(str::to_owned);
                }
                if o.name.is_none() {
                    o.name = m.get("accountName").and_then(txt);
                }
                if o.handle.is_none() {
                    o.handle = m.get("channelHandle").and_then(txt).filter(|h| h.starts_with('@'));
                }
                if o.photo.is_none() {
                    o.photo = m.get("accountPhoto").and_then(|p| p["thumbnails"].as_array()).and_then(|t| t.last()).and_then(|t| t["url"].as_str()).map(|u| if u.starts_with("//") { format!("https:{u}") } else { u.to_owned() });
                }
                // client TV : l'e-mail est la ligne sous le nom du compte (« accountByline »)
                if o.email.is_none() {
                    for k in ["accountByline", "email"] {
                        if let Some(e) = m.get(k).and_then(txt) {
                            let at = e.find('@').unwrap_or(0);
                            if at > 0 && e[at..].contains('.') && !e.contains(char::is_whitespace) {
                                o.email = Some(e);
                                break;
                            }
                        }
                    }
                }
                for (k, x) in m {
                    if let Some(s) = x.as_str() {
                        let id = match k.as_str() {
                            "clientCacheKey" if !s.starts_with("UC") && s.len() == 22 => format!("UC{s}"),
                            "clientCacheKey" | "channelId" | "externalChannelId" if s.starts_with("UC") && s.len() == 24 => s.to_owned(),
                            _ => continue,
                        };
                        if !o.chans.contains(&id) {
                            o.chans.push(id);
                        }
                    } else {
                        walk(x, o);
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, o)),
            _ => {}
        }
    }
    let mut o = Ids::default();
    walk(v, &mut o);
    o
}

/// E-mail masqué pour le journal (n•••@gmail.com).
pub fn mask(e: &str) -> String {
    match e.split_once('@') {
        Some((u, d)) => format!("{}•••@{d}", u.chars().next().unwrap_or('?')),
        None => "•••".into(),
    }
}

/// Premier objet `key` trouvé dans l'arbre JSON.
fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find_key(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

/// Notifications de la chaîne d'une vidéo (bouton « Abonné » de l'appli web) : « N all|perso|none » (état actuel),
/// puis « o all|perso|none TAB jeton » pour chaque choix. Rien si on n'est pas abonné.
pub fn notif_get(dev: &str, c: &str, v: &str) -> Result<String, String> {
    let c = session(dev, c)?;
    // vidéo : réponse « next » ; chaîne (UC…) : sa page (« browse »), bouton Abonné de l'en-tête
    let r = if v.len() == 24 && v.starts_with("UC") { innertube("browse", &c, json!({"browseId": v}))? } else { innertube("next", &c, json!({"videoId": v}))? };
    let Some(t) = find_key(&r, "subscriptionNotificationToggleButtonRenderer") else {
        // nouveau format (page de chaîne) : subscribeButtonViewModel → liste des choix (listItemViewModel),
        // icône NOTIFICATIONS_*, isSelected pour l'état actuel, jeton modifyChannelNotificationPreferenceEndpoint
        let Some(sb) = find_key(&r, "subscribeButtonViewModel") else { return Ok(String::new()) };
        fn items<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
            match v {
                Value::Object(m) => {
                    if let Some(x) = m.get("listItemViewModel") {
                        out.push(x);
                        return;
                    }
                    m.values().for_each(|x| items(x, out));
                }
                Value::Array(a) => a.iter().for_each(|x| items(x, out)),
                _ => {}
            }
        }
        let mut v = Vec::new();
        items(&sb["onShowSubscriptionOptions"], &mut v);
        let kind = |icon: &str| match icon {
            "NOTIFICATIONS_ACTIVE" => "all",
            "NOTIFICATIONS_NONE" => "perso",
            "NOTIFICATIONS_OFF" => "none",
            _ => "",
        };
        let mut o = String::new();
        for it in v {
            let k = kind(find_key(&it["leadingImage"], "imageName").and_then(|x| x.as_str()).unwrap_or(""));
            let Some(p) = find_key(it, "modifyChannelNotificationPreferenceEndpoint").and_then(|e| e["params"].as_str()) else { continue };
            if k.is_empty() {
                continue;
            }
            if it["isSelected"].as_bool() == Some(true) {
                o.insert_str(0, &format!("N {k}\n"));
            }
            o.push_str(&format!("o {k}\t{p}\n"));
        }
        return Ok(o);
    };
    let kind = |icon: &str| match icon {
        "NOTIFICATIONS_ACTIVE" => "all",
        "NOTIFICATIONS_NONE" => "perso",
        "NOTIFICATIONS_OFF" => "none",
        _ => "",
    };
    let cur = t["currentStateId"].as_i64().unwrap_or(-1);
    let mut o = String::new();
    for s in t["states"].as_array().into_iter().flatten() {
        if s["stateId"].as_i64() == Some(cur) {
            let k = kind(find_key(&s["state"], "iconType").and_then(|x| x.as_str()).unwrap_or(""));
            o.push_str(&format!("N {k}\n"));
        }
    }
    let mut items = Vec::new();
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => {
                if let Some(x) = m.get("menuServiceItemRenderer") {
                    out.push(x);
                    return;
                }
                m.values().for_each(|x| walk(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    walk(&t["command"], &mut items);
    for it in items {
        let k = kind(it["icon"]["iconType"].as_str().unwrap_or(""));
        if let (false, Some(p)) = (k.is_empty(), find_key(&it["serviceEndpoint"], "params").and_then(|x| x.as_str())) {
            o.push_str(&format!("o {k}\t{p}\n"));
        }
    }
    Ok(o)
}

/// Publie un commentaire sous une vidéo avec la session web du compte (comme le lecteur web : jeton
/// « createCommentParams » de la section des commentaires, puis comment/create_comment).
pub fn comment_post(dev: &str, c: &str, v: &str, text: &str) -> Result<String, String> {
    let c = session(dev, c)?;
    let r = innertube("next", &c, json!({"videoId": v}))?;
    // section des commentaires : sa suite (continuation) donne l'en-tête avec le champ « Ajouter un commentaire »
    fn sections<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => {
                if let Some(s) = m.get("itemSectionRenderer") {
                    out.push(s);
                }
                m.values().for_each(|x| sections(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| sections(x, out)),
            _ => {}
        }
    }
    let mut ss = Vec::new();
    sections(&r, &mut ss);
    let sec = ss.into_iter().find(|s| s["sectionIdentifier"].as_str() == Some("comment-item-section")).ok_or("section des commentaires introuvable")?;
    let tok = find_key(sec, "continuationCommand").and_then(|x| x["token"].as_str()).ok_or("commentaires fermés")?;
    let r2 = innertube("next", &c, json!({"continuation": tok}))?;
    let params = find_key(&r2, "createCommentParams").and_then(|x| x.as_str()).ok_or("publication impossible (commentaires fermés ?)")?;
    let res = innertube("comment/create_comment", &c, json!({"createCommentParams": params, "commentText": text}))?;
    let ok = res["actionResult"]["status"].as_str() == Some("STATUS_SUCCEEDED") || res.to_string().contains("STATUS_SUCCEEDED");
    if !ok {
        return Err("YouTube a refusé le commentaire".into());
    }
    println!("commentaire publié sous {v} ({dev})");
    // gardé pour l'afficher en tête des commentaires de ce compte (la liste de l'API ne le place pas devant)
    let id = find_key(&res, "commentId").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    Ok(format!("i {id}\nok Commentaire publié\n"))
}

/// Identifiants des commentaires du compte `me` sur la première page des commentaires du site (session web) :
/// ceux publiés depuis le site ou le téléphone, que la liste de l'API ne met pas en tête.
pub fn own_web_comments(dev: &str, v: &str, me: &str) -> Vec<String> {
    let run = || -> Result<Vec<String>, String> {
        let c = session(dev, "")?;
        let r = innertube("next", &c, json!({"videoId": v}))?;
        fn sections<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
            match v {
                Value::Object(m) => {
                    if let Some(s) = m.get("itemSectionRenderer") {
                        out.push(s);
                    }
                    m.values().for_each(|x| sections(x, out));
                }
                Value::Array(a) => a.iter().for_each(|x| sections(x, out)),
                _ => {}
            }
        }
        let mut ss = Vec::new();
        sections(&r, &mut ss);
        let sec = ss.into_iter().find(|s| s["sectionIdentifier"].as_str() == Some("comment-item-section")).ok_or("commentaires introuvables")?;
        let tok = find_key(sec, "continuationCommand").and_then(|x| x["token"].as_str()).ok_or("commentaires fermés")?;
        let r2 = innertube("next", &c, json!({"continuation": tok}))?;
        let mut out = Vec::new();
        for m in r2["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array().into_iter().flatten() {
            let p = &m["payload"]["commentEntityPayload"];
            if p["author"]["channelId"].as_str() == Some(me) {
                if let Some(id) = p["properties"]["commentId"].as_str().filter(|id| !id.contains('.')) {
                    out.push(id.to_owned());
                }
            }
        }
        Ok(out)
    };
    match run() {
        Ok(v) => v,
        Err(e) => {
            if !e.contains("session") {
                println!("commentaires du compte ({dev}) : {e}");
            }
            vec![]
        }
    }
}

/// Jetons d'action d'un commentaire du site (« engagementToolbarSurfaceEntityPayload ») : J'aime, ne plus aimer,
/// Je n'aime pas, ne plus ne pas aimer (performCommentActionEndpoint), réponse (createReplyParams).
#[derive(Clone, Default)]
struct CmTok {
    like: String,
    unlike: String,
    dislike: String,
    undislike: String,
    reply: String,
    /// paramètres du panneau « Signaler » (PAabuse_report) du commentaire
    report: String,
}

/// Jetons des commentaires déjà vus : (compte TV, commentaire) → (instant, jetons). Valables 30 min.
static CMTOK: Mutex<Option<HashMap<String, (std::time::Instant, CmTok)>>> = Mutex::new(None);

/// Jetons d'un commentaire (identifiant commun à l'API officielle et au site) : pages des commentaires du site
/// parcourues (6 au plus, ordre « Meilleurs commentaires », proche de celui de l'API) jusqu'à le trouver.
fn cm_tokens(dev: &str, c: &str, v: &str, cid: &str) -> Result<CmTok, String> {
    let k = format!("{dev}/{cid}");
    if let Some((t, x)) = CMTOK.lock().unwrap().get_or_insert_default().get(&k).cloned() {
        if t.elapsed().as_secs() < 1800 {
            return Ok(x);
        }
    }
    let r = innertube("next", c, json!({"videoId": v}))?;
    fn sections<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => {
                if let Some(s) = m.get("itemSectionRenderer") {
                    out.push(s);
                }
                m.values().for_each(|x| sections(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| sections(x, out)),
            _ => {}
        }
    }
    let mut ss = Vec::new();
    sections(&r, &mut ss);
    let sec = ss.into_iter().find(|s| s["sectionIdentifier"].as_str() == Some("comment-item-section")).ok_or("commentaires introuvables")?;
    let mut tok = find_key(sec, "continuationCommand").and_then(|x| x["token"].as_str()).ok_or("commentaires fermés")?.to_owned();
    let cmd = |x: &Value, key: &str| x[key]["innertubeCommand"]["performCommentActionEndpoint"]["action"].as_str().unwrap_or("").to_owned();
    for _ in 0..6 {
        let r2 = innertube("next", c, json!({"continuation": tok}))?;
        // barres d'actions, par clé d'entité
        let mut bars: HashMap<String, CmTok> = HashMap::new();
        for m in r2["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array().into_iter().flatten() {
            if let Some(t) = m["payload"].get("engagementToolbarSurfaceEntityPayload") {
                let key = m["entityKey"].as_str().or(t["key"].as_str()).unwrap_or("").to_owned();
                let reply = find_key(&t["replyCommand"], "createReplyParams").and_then(|x| x.as_str()).unwrap_or("").to_owned();
                let report = find_key(&t["menuCommand"], "globalConfiguration").and_then(|g| g["params"].as_str()).unwrap_or("").to_owned();
                bars.insert(key, CmTok { like: cmd(t, "likeCommand"), unlike: cmd(t, "unlikeCommand"), dislike: cmd(t, "dislikeCommand"), undislike: cmd(t, "undislikeCommand"), reply, report });
            }
        }
        // commentaires de la page : identifiant → barre
        fn vms<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
            match v {
                Value::Object(m) => {
                    if m.contains_key("commentId") && m.contains_key("toolbarSurfaceKey") {
                        out.push(v);
                    }
                    m.values().for_each(|x| vms(x, out));
                }
                Value::Array(a) => a.iter().for_each(|x| vms(x, out)),
                _ => {}
            }
        }
        let mut vs = Vec::new();
        vms(&r2, &mut vs);
        let now = std::time::Instant::now();
        let mut found = None;
        {
            let mut g = CMTOK.lock().unwrap();
            let map = g.get_or_insert_default();
            for x in vs {
                let (Some(id), Some(sk)) = (x["commentId"].as_str(), x["toolbarSurfaceKey"].as_str()) else { continue };
                if let Some(t) = bars.get(sk) {
                    map.insert(format!("{dev}/{id}"), (now, t.clone()));
                    if id == cid {
                        found = Some(t.clone());
                    }
                }
            }
        }
        if let Some(t) = found {
            return Ok(t);
        }
        // page suivante : dernier élément « continuation » des commentaires (pas ceux des réponses)
        let next = r2["onResponseReceivedEndpoints"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|e| {
                [&e["reloadContinuationItemsCommand"]["continuationItems"], &e["appendContinuationItemsAction"]["continuationItems"]]
                    .into_iter()
                    .filter_map(|x| x.as_array())
                    .flatten()
                    .collect::<Vec<_>>()
            })
            .filter_map(|it| it["continuationItemRenderer"]["continuationEndpoint"]["continuationCommand"]["token"].as_str())
            .last()
            .map(str::to_owned);
        match next {
            Some(t) => tok = t,
            None => break,
        }
    }
    Err("commentaire introuvable sur le site".into())
}

/// Action sur un commentaire avec la session web du compte : like / unlike / dislike / undislike, reply (texte),
/// check (jetons trouvés, rien n'est envoyé).
pub fn comment_act(dev: &str, v: &str, cid: &str, act: &str, text: &str) -> Result<String, String> {
    let c = session(dev, "")?;
    // DIAG temporaire (lecture seule) : où le site range le signalement d'un commentaire
    let t = cm_tokens(dev, &c, v, cid)?;
    let action = match act {
        "like" => &t.like,
        "unlike" => &t.unlike,
        "dislike" => &t.dislike,
        "undislike" => &t.undislike,
        "check" => {
            return Ok(format!(
                "ok jetons : j'aime {} / je n'aime pas {} / réponse {}\n",
                !t.like.is_empty() && !t.unlike.is_empty(),
                !t.dislike.is_empty() && !t.undislike.is_empty(),
                !t.reply.is_empty()
            ))
        }
        "reply" => {
            if t.reply.is_empty() {
                return Err("réponses fermées".into());
            }
            let res = innertube("comment/create_comment_reply", &c, json!({"createReplyParams": t.reply, "commentText": text}))?;
            if !res.to_string().contains("STATUS_SUCCEEDED") {
                return Err("YouTube a refusé la réponse".into());
            }
            println!("réponse publiée au commentaire {cid} de {v} ({dev})");
            return Ok("ok Réponse publiée\n".into());
        }
        _ => return Err("action inconnue".into()),
    };
    if action.is_empty() {
        return Err("action indisponible".into());
    }
    innertube("comment/perform_comment_action", &c, json!({"actions": [action]}))?;
    println!("commentaire {cid} de {v} : {act} ({dev})");
    Ok("ok\n".into())
}

/// Notifications YouTube du compte (cloche des chaînes, comme sur le téléphone), par la session web : vidéos
/// annoncées (identifiant, texte de la notification), les plus récentes d'abord. Lecture seule (la liste n'est
/// pas marquée comme lue).
pub fn notifications(dev: &str) -> Result<Vec<(String, String)>, String> {
    let c = session(dev, "")?;
    let v = innertube("notification/get_notification_menu", &c, json!({"notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX"}))?;
    fn all<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => {
                if let Some(n) = m.get("notificationRenderer") {
                    out.push(n);
                    return;
                }
                m.values().for_each(|x| all(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| all(x, out)),
            _ => {}
        }
    }
    let mut ns = Vec::new();
    all(&v, &mut ns);
    let txt = |v: &Value| -> String {
        v["simpleText"].as_str().map(str::to_owned).unwrap_or_else(|| v["runs"].as_array().map(|r| r.iter().filter_map(|x| x["text"].as_str()).collect()).unwrap_or_default())
    };
    Ok(ns
        .into_iter()
        .filter_map(|n| {
            let id = n["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str()?.to_owned();
            Some((id, txt(&n["shortMessage"]).replace(['\t', '\n', '\r'], " ")))
        })
        .take(20)
        .collect())
}

/// Formulaire « Signaler » d'un commentaire (comme le site : panneau PAabuse_report, puis le parcours
/// « abuse_report_flow ») : clé de l'état du parcours, état, et pour chaque motif sa commande de navigation.
#[derive(Clone)]
struct ReportForm {
    key: String,
    state: Value,
    reasons: Vec<(String, String, Value)>,
}
static REPORTS: Mutex<Option<HashMap<String, (std::time::Instant, ReportForm)>>> = Mutex::new(None);

fn report_form(dev: &str, c: &str, v: &str, cid: &str) -> Result<ReportForm, String> {
    let t = cm_tokens(dev, c, v, cid)?;
    if t.report.is_empty() {
        return Err("ce commentaire ne peut pas être signalé".into());
    }
    let p = innertube("get_panel", c, json!({"panelId": "PAabuse_report", "params": t.report}))?;
    let mut reasons = Vec::new();
    fn radios<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => {
                if let Some(r) = m.get("radioButtonItemViewModel") {
                    out.push(r);
                    return;
                }
                m.values().for_each(|x| radios(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| radios(x, out)),
            _ => {}
        }
    }
    let mut rs = Vec::new();
    radios(&p, &mut rs);
    for r in rs {
        // motifs traités dans YouTube (pas ceux qui ouvrent une page d'aide, comme « Problème juridique »)
        if r["command"]["innertubeCommand"]["getFlowCommand"].is_object() {
            reasons.push((r["key"].as_str().unwrap_or("").to_owned(), r["text"].as_str().unwrap_or("").to_owned(), r["command"].clone()));
        }
    }
    let m = p["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array().and_then(|a| a.iter().find(|m| m["payload"]["flowStateEntity"].is_object())).ok_or("formulaire de signalement illisible")?;
    if reasons.is_empty() {
        return Err("aucun motif de signalement proposé".into());
    }
    Ok(ReportForm { key: m["entityKey"].as_str().unwrap_or("").to_owned(), state: m["payload"]["flowStateEntity"].clone(), reasons })
}

/// Motifs pour signaler un commentaire : « r CLÉ TAB libellé ».
pub fn comment_report_reasons(dev: &str, v: &str, cid: &str) -> Result<String, String> {
    let c = session(dev, "")?;
    let f = report_form(dev, &c, v, cid)?;
    let o = f.reasons.iter().map(|(k, t, _)| format!("r {k}\t{}\n", t.replace(['\t', '\n'], " "))).collect();
    REPORTS.lock().unwrap().get_or_insert_default().insert(format!("{dev}/{cid}"), (std::time::Instant::now(), f));
    Ok(o)
}

/// Signale un commentaire pour le motif `key` (choisi et confirmé sur la TV) : comme le site, l'état du parcours
/// reçoit le motif et sa commande, puis il est envoyé à « flow » ; une page de détails éventuelle est passée
/// (sans commentaire libre), jusqu'à la page de confirmation de YouTube.
pub fn comment_report(dev: &str, v: &str, cid: &str, key: &str) -> Result<String, String> {
    let c = session(dev, "")?;
    let k = format!("{dev}/{cid}");
    let cached = REPORTS.lock().unwrap().get_or_insert_default().get(&k).filter(|x| x.0.elapsed().as_secs() < 600).map(|x| x.1.clone());
    let f = match cached {
        Some(f) => f,
        None => report_form(dev, &c, v, cid)?,
    };
    let (_, _, cmd) = f.reasons.iter().find(|r| r.0 == key).ok_or("motif inconnu")?.clone();
    let mut state = f.state.clone();
    let ar = &mut state["abuseReportFlowState"];
    ar["reasonKey"] = json!(key);
    ar["navigationEnabled"] = json!(true);
    ar["isReportFormDirty"] = json!(true);
    ar["navigationCommand"] = cmd.clone();
    let mut gfc = cmd["innertubeCommand"]["getFlowCommand"].clone();
    let mut ekey = gfc["flowStateEntityKey"].as_str().unwrap_or(&f.key).to_owned();
    for step in 0..4 {
        let body = json!({"flowId": gfc["flowId"], "targetId": gfc["targetId"], "flowState": state, "flowStateEntityKey": ekey});
        let r = innertube("flow", &c, body)?;
        let s = r.to_string();
        let steps: Vec<String> = {
            let mut v = Vec::new();
            fn ids(x: &Value, out: &mut Vec<String>) {
                match x {
                    Value::Object(m) => {
                        if let Some(s) = m.get("stepId").and_then(|s| s.as_str()) {
                            out.push(s.to_owned());
                        }
                        m.values().for_each(|y| ids(y, out));
                    }
                    Value::Array(a) => a.iter().for_each(|y| ids(y, out)),
                    _ => {}
                }
            }
            ids(&r, &mut v);
            v
        };
        println!("signalement de commentaire ({dev}) : étape {step}, réponse {:?}", steps);
        if s.contains("reportFormConfirmationPageViewModel") {
            REPORTS.lock().unwrap().get_or_insert_default().remove(&k);
            return Ok("m Commentaire signalé à YouTube\n".into());
        }
        // étape suivante (page de détails) : nouvel état du parcours, et sa commande de navigation
        let Some(m) = r["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array().and_then(|a| a.iter().find(|m| m["payload"]["flowStateEntity"].is_object())) else { break };
        state = m["payload"]["flowStateEntity"].clone();
        ekey = m["entityKey"].as_str().unwrap_or(&ekey).to_owned();
        let next = state["abuseReportFlowState"]["navigationCommand"]["innertubeCommand"]["getFlowCommand"].clone();
        let next = if next.is_object() { next } else { find_key(&r["content"], "getFlowCommand").cloned().unwrap_or(Value::Null) };
        if !next.is_object() {
            break;
        }
        state["abuseReportFlowState"]["navigationEnabled"] = json!(true);
        gfc = next;
    }
    Err("YouTube n'a pas confirmé le signalement".into())
}

/// Change les notifications d'une chaîne (jeton d'un choix donné par `notif_get`).
pub fn notif_set(dev: &str, c: &str, params: &str) -> Result<String, String> {
    let c = session(dev, c)?;
    innertube("notification/modify_channel_preference", &c, json!({"params": params}))?;
    println!("notifications de chaîne modifiées ({dev})");
    Ok("ok\n".into())
}

pub(crate) fn unix_now() -> i64 {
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
pub fn paris_offset(t: i64) -> i64 {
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
/// Filtres de l'historique (bouton « Tout » de l'appli TV) : Tout, Musique, Shorts, Podcasts, Vidéos.
pub const HIST_FILTERS: [&str; 5] = ["", "oggECgIIAQ==", "oggECgIQAQ==", "oggECgIoAQ==", "oggECgIgAQ=="];

pub fn page(dev: &str, c: &str, q: &str, cont: &str, f: usize) -> Result<String, String> {
    let t0 = Instant::now();
    let c = session(dev, c)?;
    let mut body = if !cont.is_empty() {
        json!({"continuation": cont})
    } else {
        json!({"browseId": "FEhistory"})
    };
    if !q.is_empty() && cont.is_empty() {
        body["query"] = json!(q);
    }
    if cont.is_empty() && f > 0 && f < HIST_FILTERS.len() {
        body["params"] = json!(HIST_FILTERS[f]);
    }
    let v = innertube("browse", &c, body)?;
    if logged_out(&v) {
        return Err("session web non connectée (cookies expirés)".into());
    }
    let (mut days, mut next) = crate::home::web_history(&v);
    // filtres : « Shorts » → tous en Shorts (ceux de plus d'une minute arrivent comme des vidéos) ;
    // « Vidéos » → sans les Shorts (YouTube les y laisse)
    let fix = |days: &mut Vec<(String, Vec<crate::home::Tile>)>| {
        for d in days.iter_mut() {
            match f {
                2 => d.1.iter_mut().for_each(|t| t.short = true),
                4 => d.1.retain(|t| !t.short),
                _ => {}
            }
        }
        days.retain(|d| !d.1.is_empty());
    };
    fix(&mut days);
    // au premier affichage, assez de jours pour remplir l'écran et anticiper le défilement
    let mut pages = 1;
    while cont.is_empty() && pages < 3 && days.len() < 8 {
        let Some(t) = next.take() else { break };
        let Ok(v2) = innertube("browse", &c, json!({"continuation": t})) else { break };
        let (mut d2, n2) = crate::home::web_history(&v2);
        fix(&mut d2);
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

/// Boutons de l'historique du site (« Suspendre l'historique » / « Activer », « Tout effacer ») : icône et
/// jeton de leur confirmation.
fn hist_buttons(v: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let acts = &v["contents"]["twoColumnBrowseResultsRenderer"]["secondaryContents"]["browseFeedActionsRenderer"]["contents"];
    for b in acts.as_array().into_iter().flatten() {
        let r = &b["buttonRenderer"];
        let Some(icon) = r["icon"]["iconType"].as_str() else { continue };
        let ce = &r["navigationEndpoint"]["confirmDialogEndpoint"]["content"]["confirmDialogRenderer"]["confirmButton"]["buttonRenderer"]["serviceEndpoint"];
        let tok = ce["feedbackEndpoint"]["feedbackToken"].as_str().unwrap_or("");
        out.push((icon.to_owned(), tok.to_owned()));
    }
    out
}

/// Historique : « state » (« p 1 » si suspendu), « pause », « resume », « clear » (boutons du site, confirmés).
pub fn ctl(dev: &str, c: &str, a: &str) -> Result<String, String> {
    let c = session(dev, c)?;
    let v = innertube("browse", &c, json!({"browseId": "FEhistory"}))?;
    if logged_out(&v) {
        return Err("session web non connectée (cookies expirés)".into());
    }
    let bs = hist_buttons(&v);
    // suspendu : le bouton de pause a disparu (remplacé par « Activer »)
    let paused = !bs.iter().any(|b| b.0.starts_with("PAUSE"));
    let tok = match a {
        "state" => return Ok(format!("p {}\n", paused as u8)),
        "pause" => bs.iter().find(|b| b.0.starts_with("PAUSE")),
        "resume" => bs.iter().find(|b| !b.0.starts_with("PAUSE") && b.0 != "DELETE" && b.0 != "SETTINGS" && !b.1.is_empty()),
        "clear" => bs.iter().find(|b| b.0 == "DELETE"),
        _ => return Err("action inconnue".into()),
    }
    .map(|b| b.1.clone())
    .filter(|t| !t.is_empty())
    .ok_or("bouton introuvable sur la page de l'historique")?;
    innertube("feedback", &c, json!({"feedbackTokens": [tok], "isFeedbackTokenUnencrypted": false, "shouldMerge": false}))?;
    println!("historique {dev} : {a} (bouton du site)");
    Ok("ok\n".into())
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
    let c = session(dev, c)?;
    let v = innertube("account/account_menu", &c, json!({}))?;
    if logged_out(&v) {
        return Err("session web non connectée (cookies expirés ou incomplets)".into());
    }
    let n = find_text(&v, "accountName").ok_or("compte introuvable dans la session web")?;
    let h = find_text(&v, "channelHandle").unwrap_or_default();
    println!("historique : session web de « {n} » vérifiée");
    Ok(format!("n {n}\nh {h}\n"))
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

/// Lecture sur la TV : au premier appel pour une vidéo, déclaration du visionnage (historique) ;
/// ensuite, temps regardé jusqu'à `t` (s) pour une vidéo de `d` s (reprise sur les autres appareils).
pub fn report(dev: &str, c: &str, v: &str, t: f64, d: f64, paused: bool, seg: Option<f64>, last: bool) -> Result<String, String> {
    let c = session(dev, c)?;
    let known = TRACKS.lock().unwrap().get_or_insert_default().get(dev).is_some_and(|x| x.v == v);
    if !known {
        let w = web_cfg(&c)?;
        let mut body = json!({"videoId": v, "racyCheckOk": true, "contentCheckOk": true, "playbackContext": {"contentPlaybackContext": {"html5Preference": "HTML5_PREF_WANTS"}}});
        let po = crate::pot::token(&w.dsid);
        if let Some(t) = &po {
            body["serviceIntegrityDimensions"] = json!({"poToken": t});
        }
        let p = innertube(
            "player",
            &c,
            body,
        )?;
        if logged_out(&p) {
            return Err("session web non connectée (cookies expirés)".into());
        }
        let pt = &p["playbackTracking"];
        // format de SmartTube (client Android TV libre dont l'historique fonctionne) : adresses minimales sur
        // www.youtube.com, avec seulement docid, len, cmt (st/et), cpn et les ei / vm / of de la réponse « player »
        let Some(pb) = pt["videostatsPlaybackUrl"]["baseUrl"].as_str() else {
            if po.is_some() {
                crate::pot::drop_token(&w.dsid);
            }
            let ps = &p["playabilityStatus"];
            return Err(format!("pas d'adresse de suivi ({} : {})", ps["status"].as_str().unwrap_or("?"), ps["reason"].as_str().or(ps["errorScreen"]["playerErrorMessageRenderer"]["reason"]["simpleText"].as_str()).unwrap_or("")));
        };
        let ids = track_ids(pb);
        let cpn = cpn();
        // déclaration (rt ≈ 2 s : chargement de la page dans le lecteur web)
        let rt = 2.0;
        let u = format!(
            "https://www.youtube.com/api/stats/playback?{}&mos=0&volume=100&cbr=Chrome&cbrver=157.0.0.0&c=WEB&cver={}&cplayer=UNIPLAYER&cos=Windows&cosver=10.0&cplatform=DESKTOP&hl=fr_FR&cr=FR&uga=m21&len={d:.3}&rtn=10&afmt=251&muted=0&conn=1{ids}",
            common(&cpn, t, rt, &w.ver),
            w.ver
        );
        post_ping(&u, &c, &w, v)?;
        println!("historique {dev} : {v} ajoutée à l'historique");
        let mut g = TRACKS.lock().unwrap();
        let m = g.get_or_insert_default();
        if m.len() > 200 {
            m.clear();
        }
        m.insert(dev.to_owned(), Track { v: v.to_owned(), cpn, ids, last: t, t0: Instant::now() - Duration::from_secs(2), rti: rt, n: 0 });
    }
    let w = web_cfg(&c)?;
    let (url, st) = {
        let mut g = TRACKS.lock().unwrap();
        let tr = g.get_or_insert_default().get_mut(dev).ok_or("suivi perdu")?;
        // morceau regardé depuis le dernier envoi ; après un saut, il commence à la nouvelle position
        let st = seg.map_or(tr.last, |s| s).min(t);
        tr.last = t;
        let rt = tr.t0.elapsed().as_secs_f64();
        // rti : « rt » de l'envoi précédent ; rtn : celui du prochain prévu (10, 20, 30 s, puis toutes les 40 s)
        let rti = tr.rti.floor();
        tr.n += 1;
        let rtn = rt.floor() + if tr.n < 3 { 10.0 } else { 40.0 };
        tr.rti = rt;
        let state = if paused { "paused" } else { "playing" };
        // fin de lecture (sortie de la vidéo) : envoi final, comme le lecteur web en quittant la page
        let fin = if last { "&final=1" } else { "" };
        let next = if last { String::new() } else { format!("&rtn={rtn}") };
        (
            format!(
                "https://www.youtube.com/api/stats/watchtime?{}&state={state}&volume=100&cbr=Chrome&cbrver=157.0.0.0&c=WEB&cver={}&cplayer=UNIPLAYER&cos=Windows&cosver=10.0&cplatform=DESKTOP{fin}&hl=fr_FR&cr=FR&uga=m21&len={d:.3}{next}&afmt=251&idpj=-3&ldpj=-14&rti={rti}&st={st:.3}&et={t:.3}&muted=0&conn=1{}",
                common(&tr.cpn, t, rt, &w.ver),
                w.ver,
                tr.ids
            ),
            st,
        )
    };
    post_ping(&url, &c, &w, v)?;
    // vidéo quittée : la prochaine lecture (même vidéo) est une nouvelle séance, déclarée de nouveau
    if last {
        TRACKS.lock().unwrap().get_or_insert_default().remove(dev);
    }
    println!("historique {dev} : {v} temps regardé {st:.0} → {t:.0} s / {d:.0} s{}{}", if paused { " (pause)" } else { "" }, if last { " (fin)" } else { "" });
    Ok("ok\n".into())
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

