//! Liaison de la session web (historique YouTube) depuis un ordinateur, sur le serveur du home lab :
//! la TV demande un code (affiché à l'écran), la personne ouvre la page du serveur, saisit le code et donne
//! les cookies youtube.com ; le serveur les vérifie et les garde pour tout le compte de la TV.
//! Un code ne sert qu'une fois et expire au bout de 10 min : plusieurs personnes peuvent lier en même temps.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct Code {
    acct: String,
    tv_name: String,
    /// nom de la TV (réglages Android) et « Marque Modèle », envoyés par l'appli
    tv: (String, String),
    at: Instant,
    /// liée : nom du compte de la session web
    done: Option<String>,
    /// session refusée (pas le compte de la TV) : message pour la page
    err: Option<String>,
}

static CODES: Mutex<Option<HashMap<String, Code>>> = Mutex::new(None);
/// essais de code faux (fenêtre de 10 min) : au-delà de 30, la page refuse
static FAILS: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));
const TTL: Duration = Duration::from_secs(600);
/// sans 0/O, 1/I/L : lisible sur la TV
const ALPHA: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

fn norm_code(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

/// Nom des TV (réglages Android), envoyé avec chaque code de liaison ; gardé pour la télécommande web.
static TV_NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub fn tv_label(dev: &str) -> String {
    TV_NAMES.lock().unwrap().as_ref().and_then(|m| m.get(dev).cloned()).filter(|s| !s.is_empty()).unwrap_or_else(|| "TV".into())
}

/// Instance Ultimate Firefox : adresse de sa vue web (signal de vie du contrôleur), et connexions demandées
/// sur la page : jeton de la session -> (code de la TV, mot de passe de la vue, demandée à, transmise au contrôleur).
static FF_VIEW: Mutex<Option<(String, Instant)>> = Mutex::new(None);
struct FfSess {
    code: String,
    /// e-mail du compte de la TV : Google s'ouvre directement sur le mot de passe
    email: String,
    /// téléphone : densité de l'écran (« 2.75 »), vide pour un ordinateur
    mob: String,
    pw: String,
    at: Instant,
    sent: bool,
    done: bool,
    /// connexion Google réussie (Firefox arrivé sur YouTube) : la page affiche « Récupération… »
    yt: bool,
}
static FF: Mutex<Option<HashMap<String, FfSess>>> = Mutex::new(None);
/// codes dont la fenêtre Firefox a été fermée avant la fin (la page de liaison l'affiche)
static FF_CANCELLED: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const FF_TTL: Duration = Duration::from_secs(15 * 60);

fn rnd(n: usize) -> String {
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 ^ (std::process::id() as u64) << 32 | 1;
    let mut s = String::new();
    // mélange avec l'adresse d'une variable (ASLR) : imprévisible d'un démarrage à l'autre
    x ^= &s as *const String as u64;
    for _ in 0..n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.push(ALPHA[(x % ALPHA.len() as u64) as usize] as char);
    }
    s
}

/// Jeton du pont Firefox (data/push_token.txt, créé au premier démarrage, affiché dans la console).
pub fn token() -> String {
    if let Ok(t) = std::fs::read_to_string("data/push_token.txt") {
        if t.trim().len() >= 16 {
            return t.trim().to_owned();
        }
    }
    let t = rnd(24);
    let _ = std::fs::create_dir_all("data");
    let _ = std::fs::write("data/push_token.txt", &t);
    t
}

fn auth(tok: &str, view: &str) -> Result<(), String> {
    if tok.is_empty() || tok != token() {
        return Err("jeton du pont refusé".into());
    }
    let view = view.trim().trim_end_matches('/');
    if view.starts_with("http") && view.len() < 200 {
        *FF_VIEW.lock().unwrap() = Some((view.to_owned(), Instant::now()));
    }
    Ok(())
}

/// Contrôleur Firefox (toutes les 2 s) : « s jeton motdepasse » à ouvrir, « k jeton » à fermer.
pub fn ff_poll(tok: &str, view: &str) -> Result<String, String> {
    auth(tok, view)?;
    let mut g = FF.lock().unwrap();
    let m = g.get_or_insert_default();
    let mut o = String::from("ok\n");
    let gone: Vec<String> = m.iter().filter(|(_, x)| x.done || x.at.elapsed() > FF_TTL).map(|(k, _)| k.clone()).collect();
    for k in gone {
        m.remove(&k);
        o.push_str(&format!("k {k}\n"));
    }
    for (k, x) in m.iter_mut().filter(|(_, x)| !x.sent) {
        x.sent = true;
        // « s jeton motdepasse densité|- e-mail|- »
        let or = |s: &str| if s.is_empty() { "-".to_owned() } else { s.to_owned() };
        o.push_str(&format!("s {k} {} {} {}\n", x.pw, or(&x.mob), or(&x.email)));
    }
    Ok(o)
}

/// Cookies d'un Firefox temporaire où la personne vient de se connecter : session liée au compte du code.
pub fn push(tok: &str, view: &str, sess: &str, body: &str) -> Result<String, String> {
    auth(tok, view)?;
    let code = FF.lock().unwrap().as_ref().and_then(|m| m.get(sess)).filter(|x| !x.done).map(|x| x.code.clone()).ok_or("connexion inconnue ou terminée")?;
    let c = norm_cookies(body).ok_or("cookies youtube.com incomplets")?;
    let n = match complete_ff(&code, &c) {
        Ok(n) => n,
        Err(e) => {
            // pas le compte de la TV : Firefox fermé, la page affiche pourquoi
            if e.starts_with("Ce n'est pas le compte") {
                if let Some(x) = CODES.lock().unwrap().get_or_insert_default().get_mut(&code) {
                    x.err = Some(e.clone());
                }
                if let Some(x) = FF.lock().unwrap().get_or_insert_default().get_mut(sess) {
                    x.done = true;
                }
                println!("liaison web : session refusée (code {code}) : autre compte");
            }
            return Err(e);
        }
    };
    if let Some(x) = FF.lock().unwrap().get_or_insert_default().get_mut(sess) {
        x.done = true;
    }
    Ok(format!("ok\nn {n}\n"))
}

/// Lie la session au compte du code (le serveur la renouvelle ensuite lui-même).
fn complete_ff(code: &str, c: &str) -> Result<String, String> {
    let acct = {
        let g = CODES.lock().unwrap();
        g.as_ref().and_then(|m| m.get(code)).filter(|x| x.at.elapsed() < TTL && x.done.is_none()).map(|x| x.acct.clone())
    }
    .ok_or("code expiré")?;
    let name = crate::history::link(&acct, c)?;
    crate::history::mark_ff(&acct, false);
    if let Some(x) = CODES.lock().unwrap().get_or_insert_default().get_mut(code) {
        x.done = Some(name.clone());
    }
    println!("liaison web : session de « {name} » liée depuis Firefox (code {code})");
    Ok(name)
}

/// Firefox arrivé sur YouTube (mot de passe accepté) : la page passe à « Récupération des informations du compte ».
pub fn ff_yt(tok: &str, view: &str, sess: &str) -> Result<String, String> {
    auth(tok, view)?;
    if let Some(x) = FF.lock().unwrap().get_or_insert_default().get_mut(sess).filter(|x| !x.done) {
        x.yt = true;
        println!("liaison web : connexion Google réussie (code {}), récupération de la session", x.code);
    }
    Ok("ok\n".into())
}

/// Session introuvable après la connexion : la page revient à l'étape 2 avec ce message.
pub fn ff_fail(tok: &str, view: &str, sess: &str) -> Result<String, String> {
    auth(tok, view)?;
    let code = {
        let mut g = FF.lock().unwrap();
        let Some(x) = g.get_or_insert_default().get_mut(sess).filter(|x| !x.done) else { return Ok("ok\n".into()) };
        x.done = true;
        x.code.clone()
    };
    if let Some(c) = CODES.lock().unwrap().get_or_insert_default().get_mut(&code) {
        c.err = Some("Les informations du compte n'ont pas pu être récupérées : reconnectez-vous avec votre compte Google.".into());
    }
    println!("liaison web : session introuvable après la connexion (code {code})");
    Ok("ok\n".into())
}

/// Fenêtre Firefox fermée sur la page avant la fin : ce Firefox est fermé (le contrôleur reçoit « k jeton »).
pub fn ff_cancel(sess: &str) -> Result<String, String> {
    let mut g = FF.lock().unwrap();
    match g.get_or_insert_default().get_mut(sess) {
        // déjà sur YouTube : la vue se ferme d'elle-même, la session est en cours de récupération
        Some(x) if !x.done && !x.yt => {
            x.done = true;
            println!("liaison web : connexion Firefox annulée (code {}, fenêtre fermée)", x.code);
            let mut c = FF_CANCELLED.lock().unwrap();
            let c = c.get_or_insert_default();
            c.retain(|_, t| t.elapsed() < TTL);
            c.insert(x.code.clone(), Instant::now());
            Ok("ok\n".into())
        }
        _ => Ok("ok\n".into()),
    }
}

/// Relais vers Ultimate Firefox Tube (page noVNC, websocket) : « /firefox/x » devient « /x » sur l'instance qui
/// s'est signalée (UT_VIEW). Requêtes ordinaires fermées après la réponse ; websocket relayé jusqu'à la fin.
pub fn ff_relay(mut s: std::net::TcpStream, line: &str, raw: &[String], rest: &[u8]) {
    use std::io::Write;
    let back = FF_VIEW.lock().unwrap().as_ref().map(|v| v.0.clone()).and_then(|u| u.split("://").nth(1).map(|h| h.split('/').next().unwrap_or("").to_owned()));
    let Some(mut b) = back.filter(|h| !h.is_empty()).and_then(|h| std::net::TcpStream::connect(h).ok()) else {
        let m = "Navigateur du home lab indisponible";
        let _ = write!(s, "HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{m}", m.len());
        return;
    };
    let mut it = line.trim_end().splitn(3, ' ');
    let (m, p, v) = (it.next().unwrap_or("GET"), it.next().unwrap_or("/"), it.next().unwrap_or("HTTP/1.1"));
    let p = p.strip_prefix("/firefox").unwrap_or(p);
    let p = if p.is_empty() || p.starts_with('?') { format!("/{p}") } else { p.to_owned() };
    let ws = raw.iter().any(|h| h.to_ascii_lowercase().starts_with("upgrade:"));
    let mut req = format!("{m} {p} {v}\r\n");
    for h in raw {
        let k = h.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        // une seule requête par connexion relayée (la suivante n'aurait pas « /firefox » retiré)
        if !ws && (k == "connection" || k == "keep-alive") {
            continue;
        }
        req.push_str(h);
    }
    if !ws {
        req.push_str("Connection: close\r\n");
    }
    req.push_str("\r\n");
    let _ = s.set_read_timeout(None);
    if b.write_all(req.as_bytes()).is_err() || b.write_all(rest).is_err() {
        return;
    }
    let (Ok(mut s2), Ok(mut b2)) = (s.try_clone(), b.try_clone()) else { return };
    let t = std::thread::spawn(move || {
        let _ = std::io::copy(&mut s2, &mut b2);
        let _ = b2.shutdown(std::net::Shutdown::Write);
    });
    let _ = std::io::copy(&mut b, &mut s);
    let _ = s.shutdown(std::net::Shutdown::Both);
    let _ = t.join();
}

/// Pour la page : « v adresse » si le contrôleur Firefox s'est signalé il y a moins d'une minute, sinon « v ».
pub fn ff_info() -> String {
    match FF_VIEW.lock().unwrap().as_ref().filter(|v| v.1.elapsed() < Duration::from_secs(60)) {
        // disponible ou non seulement : l'adresse interne du navigateur n'a pas à sortir (route ouverte au public)
        Some(_) => "v 1\n".into(),
        None => "v\n".into(),
    }
}

/// Connexion Google demandée sur la page pour un code : un Firefox temporaire s'ouvre pour cette personne ;
/// renvoie « wait » et l'adresse de sa vue (jeton et mot de passe propres à cette connexion).
pub fn ff_start(body: &str) -> Result<String, String> {
    let field = |k: &str| body.split('&').find_map(|kv| kv.strip_prefix(k).and_then(|x| x.strip_prefix('='))).map(form_dec).unwrap_or_default();
    let code = norm_code(&field("code"));
    let ok = CODES.lock().unwrap().as_ref().and_then(|m| m.get(&code)).is_some_and(|c| c.at.elapsed() < TTL && c.done.is_none());
    if !ok {
        FAILS.lock().unwrap().0 += 1;
        return Err("Code inconnu ou expiré : vérifiez le code affiché sur la TV.".into());
    }
    let view = FF_VIEW.lock().unwrap().as_ref().filter(|v| v.1.elapsed() < Duration::from_secs(60)).map(|v| v.0.clone()).ok_or("Navigateur du home lab indisponible : utilisez la méthode manuelle.")?;
    let mut g = FF.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.values().filter(|x| !x.done).count() >= 6 {
        return Err("Trop de connexions en cours : réessayez dans quelques minutes.".into());
    }
    FF_CANCELLED.lock().unwrap().get_or_insert_default().remove(&code);
    // nouvel essai : l'erreur du précédent ne compte plus
    if let Some(c) = CODES.lock().unwrap().get_or_insert_default().get_mut(&code) {
        c.err = None;
    }
    // un seul Firefox par code (la page relancée réutilise le même)
    m.retain(|_, x| x.code != code || x.done);
    let (tok, pw) = (rnd(20), rnd(8));
    // page ouverte sur un téléphone : Firefox en mode téléphone, à la densité de son écran
    let mob = if field("mob") == "1" { format!("{:.2}", field("dpr").parse::<f32>().unwrap_or(2.0).clamp(1.0, 4.0)) } else { String::new() };
    let acct = CODES.lock().unwrap().as_ref().and_then(|m| m.get(&code)).map(|c| c.acct.clone()).unwrap_or_default();
    drop(g);
    // e-mail du compte de la TV (Google s'ouvre sur le mot de passe, e-mail déjà saisi)
    let email = crate::acct::accounts()
        .into_iter()
        .find(|a| a.id == acct)
        .and_then(|a| crate::home::account_ids(&a).ok())
        .and_then(|i| i.email)
        .filter(|e| e.len() < 120 && e.contains('@') && !e.contains(char::is_whitespace))
        .unwrap_or_default();
    let mut g = FF.lock().unwrap();
    let m = g.get_or_insert_default();
    m.insert(tok.clone(), FfSess { code: code.clone(), email, mob, pw: pw.clone(), at: Instant::now(), sent: false, done: false, yt: false });
    println!("liaison web : connexion Firefox demandée (code {code})");
    // relayé par ce serveur (/firefox/…) : même adresse que la page de liaison, en local comme sur Internet
    let _ = view;
    let u = format!("/firefox/ut.html?path=firefox%2Fwebsockify%3Ftoken%3D{tok}&password={pw}");
    Ok(format!("wait\nu {u}\n"))
}

/// Nouveau code pour la TV : « c CODE », « u adresse de la page ».
pub fn new_code(dev: &str, host: &str, public: &str, tv: &str) -> Result<String, String> {
    let clean = |s: &str| s.chars().filter(|c| !c.is_control() && !matches!(c, '<' | '>' | '&' | '"')).take(60).collect::<String>().trim().to_owned();
    let (tn, tm) = tv.split_once('|').unwrap_or((tv, ""));
    let tv = (clean(tn), clean(tm));
    if !tv.0.is_empty() {
        TV_NAMES.lock().unwrap().get_or_insert_default().insert(dev.to_owned(), tv.0.clone());
    }
    let a = crate::acct::account_of(dev).ok_or("TV non connectée à un compte")?;
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 ^ (dev.len() as u64) << 40 | 1;
    for b in dev.bytes() {
        x = x.rotate_left(5) ^ b as u64;
    }
    let mut g = CODES.lock().unwrap();
    let m = g.get_or_insert_default();
    m.retain(|_, c| c.at.elapsed() < TTL);
    // un seul code en cours par TV
    m.retain(|_, c| !(c.acct == a.id && c.done.is_none() && c.tv_name == dev));
    let code = loop {
        let c: String = (0..6)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                ALPHA[(x % ALPHA.len() as u64) as usize] as char
            })
            .collect();
        if !m.contains_key(&c) {
            break c;
        }
    };
    m.insert(code.clone(), Code { acct: a.id.clone(), tv_name: dev.to_owned(), tv, at: Instant::now(), done: None, err: None });
    // nom local (mDNS + nginx sur l'hôte), et l'adresse IP en secours
    // TV passée par Internet : l'adresse publique qu'elle utilise (réglée à l'installation de l'appli)
    let url = if public.is_empty() { std::env::var("UT_PUBLIC_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| "http://ultimate-agent-tube.local".into()) } else { public.to_owned() };
    println!("liaison web : code {code} pour « {} » ({dev})", a.name);
    // QR code (correction élevée : le centre reste libre pour un logo) : la page avec le code déjà saisi
    let qr = qr_line(&format!("{}/link?code={code}", url.trim_end_matches('/')));
    Ok(format!("c {code}\nu {url}\ni http://{host}\n{qr}"))
}

/// QR code (correction élevée : centre libre pour un logo) : « q côté 0101… » (modules ligne par ligne).
pub fn qr_line(text: &str) -> String {
    qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::High)
        .map(|q| {
            let n = q.size();
            let bits: String = (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).map(|(x, y)| if q.get_module(x, y) { '1' } else { '0' }).collect();
            format!("q {n} {bits}\n")
        })
        .unwrap_or_default()
}

/// Code saisi sur la page : la TV qui l'affiche (« t nom », « m Marque Modèle ») et son compte (« a nom »).
pub fn info(code: &str) -> Result<String, String> {
    let code = norm_code(code);
    let c = {
        let g = CODES.lock().unwrap();
        g.as_ref().and_then(|m| m.get(&code)).filter(|c| c.at.elapsed() < TTL && c.done.is_none()).map(|c| (c.acct.clone(), c.tv.clone()))
    };
    let Some((acct, (tn, tm))) = c else {
        FAILS.lock().unwrap().0 += 1;
        return Err("Code inconnu ou expiré".into());
    };
    let an = crate::acct::accounts().into_iter().find(|a| a.id == acct).map(|a| a.name).unwrap_or_default();
    Ok(format!("t {}\nm {tm}\na {an}\n", if tn.is_empty() { "TV" } else { &tn }))
}

/// État d'un code (la TV interroge pendant qu'elle l'affiche) : « s wait », « s ok » + « n nom », « s gone ».
pub fn status(code: &str) -> String {
    let code = norm_code(code);
    let cancelled = FF_CANCELLED.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(&code));
    let fetching = FF.lock().unwrap().as_ref().is_some_and(|m| m.values().any(|x| x.code == code && x.yt && !x.done));
    let g = CODES.lock().unwrap();
    match g.as_ref().and_then(|m| m.get(&code)) {
        Some(c) if c.at.elapsed() < TTL => match &c.done {
            Some(n) => format!("s ok\nn {n}\n"),
            None if c.err.is_some() => format!("s err\ne {}\n", c.err.as_deref().unwrap_or("")),
            None if fetching => "s fetch\n".into(),
            None if cancelled => "s cancel\n".into(),
            None => "s wait\n".into(),
        },
        _ => "s gone\n".into(),
    }
}

/// Session web collée : fichier cookies.txt (Netscape) ou en-tête « Cookie: a=b; c=d ».
fn norm_cookies(s: &str) -> Option<String> {
    let mut kv: Vec<String> = Vec::new();
    if s.lines().any(|l| l.split('\t').count() >= 7) {
        for l in s.lines().map(|l| l.strip_prefix("#HttpOnly_").unwrap_or(l)) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 7 && f[0].ends_with("youtube.com") && !f[5].is_empty() {
                let k = format!("{}=", f[5].trim());
                kv.retain(|x| !x.starts_with(&k));
                kv.push(format!("{}={}", f[5].trim(), f[6].trim()));
            }
        }
    } else {
        let h = s.trim().trim_start_matches("Cookie:").trim_start_matches("cookie:").trim();
        kv = h.split(';').map(str::trim).filter(|x| x.contains('=')).map(str::to_owned).collect();
    }
    let h = kv.join("; ");
    (h.contains("SAPISID") && !h.contains(['\r', '\n'])).then_some(h)
}

fn form_dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => o.push(b' '),
            b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                Ok(v) => {
                    o.push(v);
                    i += 2;
                }
                Err(_) => o.push(b'%'),
            },
            c => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// Envoi de la page (formulaire code + cookies) : « ok », « n compte web », « t compte de la TV », ou Err.
pub fn post(body: &str) -> Result<String, String> {
    {
        let mut f = FAILS.lock().unwrap();
        if f.1.is_none_or(|t| t.elapsed() > TTL) {
            *f = (0, Some(Instant::now()));
        }
        if f.0 >= 30 {
            return Err("Trop d'essais : réessayez dans quelques minutes.".into());
        }
    }
    let field = |k: &str| body.split('&').find_map(|kv| kv.strip_prefix(k).and_then(|x| x.strip_prefix('='))).map(form_dec).unwrap_or_default();
    let code = norm_code(&field("code"));
    let acct = {
        let g = CODES.lock().unwrap();
        g.as_ref().and_then(|m| m.get(&code)).filter(|c| c.at.elapsed() < TTL && c.done.is_none()).map(|c| c.acct.clone())
    };
    let Some(acct) = acct else {
        FAILS.lock().unwrap().0 += 1;
        return Err("Code inconnu ou expiré : vérifiez le code affiché sur la TV (il change toutes les 10 minutes).".into());
    };
    let c = norm_cookies(&field("k")).ok_or("Cookies introuvables : il faut ceux de youtube.com, d'un compte connecté (avec SAPISID).")?;
    let name = crate::history::link(&acct, &c)?;
    crate::history::mark_ff(&acct, false);
    let tv = crate::acct::accounts().into_iter().find(|a| a.id == acct).map(|a| a.name).unwrap_or_default();
    if let Some(x) = CODES.lock().unwrap().get_or_insert_default().get_mut(&code) {
        x.done = Some(name.clone());
    }
    println!("liaison web : session de « {name} » liée au compte « {tv} » (code {code})");
    Ok(format!("ok\nn {name}\nt {tv}\n"))
}

/// Page de liaison en trois étapes (code de la TV, connexion YouTube, terminé).
pub const PAGE: &str = include_str!("link_page.html");
