//! Demandes d'accès des TV (accès public) et panneau d'administration (port séparé, ADMIN_PORT, 47821 par défaut).
//!
//! - Une TV hors du réseau local crée sa propre clé Ed25519 et l'envoie (`/v1/auth/request`) avec « prénom@modèle » :
//!   la demande attend dans le panneau (Accepter, Refuser, Bloquer la TV = adresse + modèle, Bloquer l'adresse).
//!   Acceptée : sa clé publique rejoint data/authorized_keys et la TV se connecte toute seule.
//! - Tant que le mot de passe par défaut du panneau n'a pas été changé, aucune demande n'est acceptée.
//! - Panneau : mot de passe seul (un administrateur), haché (PBKDF2-SHA256, 100 000 tours) dans data/admin.json,
//!   sessions de 12 h (cookie HttpOnly, SameSite=Strict), en-tête X-UTA exigé sur les écritures, 10 échecs -> 15 min.
//!   À ne pas publier sur Internet : seul le port des TV passe par le proxy.
use crate::{admin, auth};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::num::NonZeroU32;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const DB: &str = "data/access.json";
const PASS: &str = "data/admin.json";
pub const DEFAULT_PASS: &str = "Ultimate-Agent-Tube_2026";

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn rand_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    let _ = SystemRandom::new().fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ---------- base : demandes, blocages, clé de chaque TV ----------

static DBM: Mutex<Option<Value>> = Mutex::new(None);

fn with_db<R>(f: impl FnOnce(&mut Value) -> R) -> R {
    let mut g = DBM.lock().unwrap();
    let v = g.get_or_insert_with(|| std::fs::read_to_string(DB).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({"requests": [], "blocks": [], "tvkeys": {}})));
    for k in ["requests", "blocks"] {
        if !v[k].is_array() {
            v[k] = json!([]);
        }
    }
    if !v["tvkeys"].is_object() {
        v["tvkeys"] = json!({});
    }
    let before = v.to_string();
    let r = f(v);
    if v.to_string() != before {
        let _ = std::fs::write(DB, serde_json::to_string_pretty(v).unwrap_or_default());
        crate::remote::bump();
    }
    r
}

fn is_blocked(v: &Value, ip: &str, model: &str) -> bool {
    v["blocks"].as_array().into_iter().flatten().any(|b| b["ip"] == ip && (b["kind"] == "ip" || (b["kind"] == "ipmodel" && b["model"] == model)))
}

/// Demande d'accès d'une TV : corps « k <clé publique hex> / n <prénom@modèle> / d <identifiant TV> ».
pub fn request(body: &str, ip: &str) -> Result<String, String> {
    if !configured() {
        return Err("Configuration du panneau d'administration du serveur non terminée : demandes désactivées".into());
    }
    let get = |k: &str| body.lines().find_map(|l| l.strip_prefix(k).map(str::trim)).unwrap_or("").to_owned();
    let k = get("k ").to_ascii_lowercase();
    if k.len() != 64 || !k.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("clé invalide".into());
    }
    let n: String = get("n ").chars().filter(|c| !c.is_control() && *c != '\t').take(80).collect();
    let (name, model) = n.rsplit_once('@').map(|(a, b)| (a.trim().to_owned(), b.trim().to_owned())).unwrap_or_default();
    if name.is_empty() || model.is_empty() {
        return Err("prénom ou pseudo manquant".into());
    }
    let tv: String = get("d ").chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect();
    // défi à usage unique et preuve de travail (1 à 2 s de calcul sur la TV)
    let c = get("c ");
    if !auth::take_challenge(&c) || !auth::pow_ok(&c, &get("p ")) {
        auth::fail(ip);
        return Err("preuve de travail invalide : mettez l'appli à jour".into());
    }
    // 5 demandes par adresse et par 10 min
    {
        static RL: Mutex<Option<HashMap<String, Vec<Instant>>>> = Mutex::new(None);
        let mut g = RL.lock().unwrap();
        let m = g.get_or_insert_default();
        if m.len() > 10_000 {
            m.clear();
        }
        let e = m.entry(ip.to_owned()).or_default();
        e.retain(|t| t.elapsed() < Duration::from_secs(600));
        if e.len() >= 5 {
            return Err("trop de demandes depuis cette adresse, réessayez dans 10 minutes".into());
        }
        e.push(Instant::now());
    }
    if auth::key_name(&k).is_some() {
        return Ok("s accepted\n".into());
    }
    with_db(|v| {
        if is_blocked(v, ip, &model) {
            return Ok("s blocked\n".to_owned());
        }
        let reqs = v["requests"].as_array_mut().unwrap();
        // une seule demande en attente par TV (même adresse, même modèle, même prénom) : la plus récente
        reqs.retain(|r| !(r["state"] == "pending" && r["ip"] == ip && r["comment"] == n.as_str()));
        if reqs.iter().filter(|r| r["state"] == "pending" && r["ip"] == ip).count() >= 3 {
            return Err("trop de demandes en attente depuis cette adresse".to_owned());
        }
        // 20 demandes en attente au plus, toutes adresses confondues
        if reqs.iter().filter(|r| r["state"] == "pending").count() >= 20 {
            return Err("trop de demandes en attente sur ce serveur, réessayez plus tard".to_owned());
        }
        if reqs.len() > 500 {
            reqs.drain(..100);
        }
        reqs.push(json!({"id": rand_hex(8), "key": k, "comment": n, "name": name, "model": model, "ip": ip, "tv": tv, "at": now(), "state": "pending"}));
        println!("accès public : demande de « {n} » depuis {ip}");
        Ok("s pending\n".to_owned())
    })
}

/// État de la demande d'une clé : pending, accepted, refused, blocked, unknown.
pub fn status(k: &str, ip: &str) -> String {
    let k = k.to_ascii_lowercase();
    if auth::key_name(&k).is_some() {
        return "s accepted\n".into();
    }
    with_db(|v| {
        let r = v["requests"].as_array().into_iter().flatten().rev().find(|r| r["key"] == k.as_str()).cloned();
        let st = match r {
            Some(r) if is_blocked(v, ip, r["model"].as_str().unwrap_or("")) => "blocked".to_owned(),
            Some(r) => r["state"].as_str().unwrap_or("unknown").to_owned(),
            None => "unknown".into(),
        };
        format!("s {st}\n")
    })
}

/// Clé avec laquelle une TV s'est connectée (révocation depuis le panneau).
pub fn note_tv_key(tv: &str, k: &str) {
    if tv.is_empty() {
        return;
    }
    with_db(|v| {
        if v["tvkeys"][tv] != k {
            v["tvkeys"][tv] = json!(k);
        }
    });
}

// ---------- mot de passe et sessions du panneau ----------

/// Sessions : empreinte SHA-256 du jeton -> fin de validité (s), gardées dans data/admin_sessions.json
/// pour survivre aux redémarrages (le fichier seul ne permet pas de se connecter).
static SESS: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);
const SESS_DB: &str = "data/admin_sessions.json";

fn tok_hash(t: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, t.as_bytes()).as_ref().iter().map(|x| format!("{x:02x}")).collect()
}

fn with_sess<R>(f: impl FnOnce(&mut HashMap<String, u64>) -> R) -> R {
    let mut g = SESS.lock().unwrap();
    let m = g.get_or_insert_with(|| std::fs::read_to_string(SESS_DB).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default());
    let n0 = m.len();
    let t = now();
    m.retain(|_, e| *e > t);
    let n1 = m.len();
    let r = f(m);
    if n0 != n1 || n1 != m.len() {
        let _ = std::fs::write(SESS_DB, serde_json::to_string(&*m).unwrap_or_default());
    }
    r
}
static FAILS: Mutex<Option<HashMap<String, (u32, Instant)>>> = Mutex::new(None);

fn pass_db() -> Value {
    std::fs::read_to_string(PASS).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

/// Mot de passe par défaut déjà remplacé ?
pub fn configured() -> bool {
    pass_db()["changed"].as_bool() == Some(true)
}

fn hash(pass: &str, salt: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(100_000).unwrap(), salt, pass.as_bytes(), &mut out);
    out
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect()
}

fn check_pass(pass: &str) -> bool {
    let d = pass_db();
    match (d["salt"].as_str(), d["hash"].as_str()) {
        (Some(s), Some(h)) => ring::pbkdf2::verify(ring::pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(100_000).unwrap(), &unhex(s), pass.as_bytes(), &unhex(h)).is_ok(),
        // premier démarrage : mot de passe par défaut
        _ => pass == DEFAULT_PASS,
    }
}

fn set_pass(pass: &str) {
    let mut salt = [0u8; 16];
    let _ = SystemRandom::new().fill(&mut salt);
    let h = hash(pass, &salt);
    let hx = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let _ = std::fs::write(PASS, json!({"salt": hx(&salt), "hash": hx(&h), "changed": true}).to_string());
}

fn fail(ip: &str) -> bool {
    let mut g = FAILS.lock().unwrap();
    let m = g.get_or_insert_default();
    let e = m.entry(ip.to_owned()).or_insert((0, Instant::now()));
    if e.1.elapsed() > Duration::from_secs(900) {
        *e = (0, Instant::now());
    }
    e.0 += 1;
    e.0 >= lim(ip)
}

/// 10 échecs par adresse, 100 en tout (X-Real-IP falsifiable : borne globale contre l'essai en masse)
fn lim(ip: &str) -> u32 {
    if ip == "*" { 100 } else { 10 }
}

fn locked(ip: &str) -> bool {
    FAILS.lock().unwrap().get_or_insert_default().get(ip).is_some_and(|e| e.0 >= lim(ip) && e.1.elapsed() < Duration::from_secs(900))
}

/// Mode test (data/server.txt : panel_open = 1, à la main seulement) : panneau ouvert sans mot de passe.
fn open_mode() -> bool {
    admin::get("panel_open") == "1"
}

fn session_ok(cookie: &str) -> bool {
    if open_mode() {
        return true;
    }
    let t = cookie.split(';').find_map(|c| c.trim().strip_prefix("uta=")).unwrap_or("");
    t.len() == 64 && with_sess(|m| m.contains_key(&tok_hash(t)))
}

// ---------- panneau : serveur HTTP sur son propre port ----------

pub fn serve_admin() {
    let port: u16 = std::env::var("ADMIN_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(47821);
    let l = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(e) => {
            println!("panneau d'administration : port {port} indisponible ({e})");
            return;
        }
    };
    println!("panneau d'administration : http://<serveur>:{port}/{}", if configured() { "" } else { " (mot de passe par défaut à changer)" });
    if open_mode() {
        println!("ATTENTION : panneau d'administration ouvert SANS mot de passe (panel_open = 1 dans data/server.txt, mode test)");
    }
    for s in l.incoming().flatten() {
        std::thread::spawn(move || admin_conn(s));
    }
}

fn reply(s: &mut TcpStream, code: &str, ctype: &str, extra: &str, body: &str) {
    let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: {ctype}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n{extra}Connection: close\r\n\r\n{body}", body.len());
}

fn admin_conn(mut s: TcpStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    let ip = s.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let mut rd = BufReader::new(&s);
    let mut line = String::new();
    if rd.read_line(&mut line).is_err() {
        return;
    }
    let (mut clen, mut cookie, mut xuta) = (0usize, String::new(), false);
    let mut h = String::new();
    while rd.read_line(&mut h).is_ok_and(|n| n > 2) {
        if let Some((k, v)) = h.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => clen = v.trim().parse().unwrap_or(0),
                "cookie" => cookie = v.trim().to_owned(),
                "x-uta" => xuta = true,
                _ => {}
            }
        }
        h.clear();
    }
    let mut body = vec![0u8; clen.min(64 << 10)];
    if !body.is_empty() && rd.read_exact(&mut body).is_err() {
        return;
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let (method, path) = {
        let mut it = line.split(' ');
        (it.next().unwrap_or("").to_owned(), it.next().unwrap_or("/").split('?').next().unwrap_or("/").to_owned())
    };
    if method == "GET" && path == "/" {
        return reply(&mut s, "200 OK", "text/html", "", include_str!("admin_page.html"));
    }
    if !path.starts_with("/api/") {
        return reply(&mut s, "404 Not Found", "text/plain", "", "introuvable");
    }
    // écritures : en-tête X-UTA (une page d'un autre site ne peut pas l'envoyer sans autorisation)
    if method == "POST" && !xuta {
        return reply(&mut s, "403 Forbidden", "application/json", "", r#"{"error":"requête refusée"}"#);
    }
    let j = |v: Value| v.to_string();
    if path == "/api/login" && open_mode() {
        return reply(&mut s, "200 OK", "application/json", "", &j(json!({"ok": true, "must_change": false})));
    }
    if path == "/api/login" {
        if locked(&ip) || locked("*") {
            return reply(&mut s, "429 Too Many Requests", "application/json", "", &j(json!({"error": "Trop d'essais : patientez 15 minutes"})));
        }
        if !check_pass(body["password"].as_str().unwrap_or("")) {
            fail(&ip);
            fail("*");
            println!("panneau : mot de passe refusé depuis {ip}");
            return reply(&mut s, "401 Unauthorized", "application/json", "", &j(json!({"error": "Mot de passe incorrect"})));
        }
        let t = rand_hex(32);
        with_sess(|m| m.insert(tok_hash(&t), now() + 12 * 3600));
        println!("panneau : connexion depuis {ip}");
        let c = format!("Set-Cookie: uta={t}; HttpOnly; SameSite=Strict; Path=/; Max-Age=43200\r\n");
        return reply(&mut s, "200 OK", "application/json", &c, &j(json!({"ok": true, "must_change": !configured()})));
    }
    if !session_ok(&cookie) {
        return reply(&mut s, "401 Unauthorized", "application/json", "", &j(json!({"error": "connexion requise"})));
    }
    if path == "/api/logout" {
        let t = cookie.split(';').find_map(|c| c.trim().strip_prefix("uta=")).unwrap_or("").to_owned();
        with_sess(|m| m.remove(&tok_hash(&t)));
        return reply(&mut s, "200 OK", "application/json", "Set-Cookie: uta=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0\r\n", &j(json!({"ok": true})));
    }
    if path == "/api/password" {
        let p = body["new"].as_str().unwrap_or("");
        if p.chars().count() < 10 || p == DEFAULT_PASS {
            return reply(&mut s, "400 Bad Request", "application/json", "", &j(json!({"error": "Au moins 10 caractères, différent du mot de passe par défaut"})));
        }
        if configured() && !check_pass(body["old"].as_str().unwrap_or("")) {
            return reply(&mut s, "400 Bad Request", "application/json", "", &j(json!({"error": "Mot de passe actuel incorrect"})));
        }
        set_pass(p);
        println!("panneau : mot de passe changé");
        return reply(&mut s, "200 OK", "application/json", "", &j(json!({"ok": true})));
    }
    if !configured() && !open_mode() {
        return reply(&mut s, "403 Forbidden", "application/json", "", &j(json!({"error": "must_change"})));
    }
    let r: Result<Value, String> = match (method.as_str(), path.as_str()) {
        ("GET", "/api/state") => Ok(state()),
        ("POST", "/api/config") => {
            let (k, v) = (body["k"].as_str().unwrap_or(""), body["v"].as_str().unwrap_or(""));
            if admin::OPTS.iter().any(|o| o.0 == k) || matches!(k, "pot_url" | "mt_deepl" | "mt_google" | "mt_url" | "ha_key" | "auth_all") {
                admin::set_raw(k, v.trim()).map(|_| json!({"ok": true}))
            } else {
                Err("réglage inconnu".into())
            }
        }
        ("POST", "/api/request") => decide(body["id"].as_str().unwrap_or(""), body["do"].as_str().unwrap_or("")),
        ("POST", "/api/unblock") => with_db(|v| {
            let id = body["id"].as_str().unwrap_or("");
            v["blocks"].as_array_mut().unwrap().retain(|b| b["id"] != id);
            Ok(json!({"ok": true}))
        }),
        ("POST", "/api/revoke") => revoke(body["tv"].as_str().unwrap_or("")),
        ("POST", "/api/events") => Ok(json!({"v": crate::remote::wait(body["v"].as_u64().unwrap_or(0))})),
        ("POST", "/api/tv") => Ok(crate::remote::get(body["id"].as_str().unwrap_or(""))),
        ("POST", "/api/tv/cmd") => crate::remote::command(&body),
        _ => Err("route inconnue".into()),
    };
    match r {
        Ok(v) => reply(&mut s, "200 OK", "application/json", "", &v.to_string()),
        Err(e) => reply(&mut s, "400 Bad Request", "application/json", "", &j(json!({"error": e}))),
    }
}

/// Réglages, TV, demandes et blocages pour le panneau.
fn state() -> Value {
    let opts: Vec<Value> = admin::OPTS.iter().map(|o| json!({"k": o.0, "label": o.1, "desc": o.2, "choices": o.3.iter().map(|c| json!([c.0, c.1])).collect::<Vec<_>>(), "v": admin::get(o.0)})).collect();
    let text: Vec<Value> = [("pot_url", "Générateur de jetons PO", "Adresse du générateur bgutil (vide : désactivé)"), ("mt_deepl", "Traduction : clé DeepL", "Clé de l'API DeepL (gratuite : 500 000 caractères par mois), essayée en premier (vide : pas de DeepL)"), ("mt_google", "Traduction : clé Google", "Clé de l'API Google Cloud Translation (500 000 caractères gratuits par mois), après DeepL (vide : pas de Google)"), ("mt_url", "Traduction : serveur local", "Adresse d'Ultimate Translate Tube, ex. http://192.168.1.124:5000, en dernier recours (vide : désactivé)"), ("ha_key", "Home Assistant : clé", "Clé à saisir dans l'intégration Ultimate Smart Tube de Home Assistant (avec l'adresse du serveur, port 47820)")]
        .iter()
        .map(|(k, l, d)| json!({"k": k, "label": l, "desc": d, "v": admin::get(k)}))
        .collect();
    let keys = auth::keys_list();
    with_db(|v| {
        let tvkeys = v["tvkeys"].clone();
        let tvs: Vec<Value> = admin::tvs_list()
            .into_iter()
            .map(|(id, name, ver, profiles, seen)| {
                let k = tvkeys[&id].as_str().unwrap_or("");
                let kn = keys.iter().find(|x| x.0 == k).map(|x| x.1.clone());
                json!({"id": id, "code": admin::code(&id), "name": name, "ver": ver, "profiles": profiles, "seen": seen, "key": kn, "online": crate::remote::online(&id)})
            })
            .collect();
        json!({
            "opts": opts, "text": text,
            "auth_all": admin::get("auth_all") == "1",
            "open": open_mode(),
            "version": env!("CARGO_PKG_VERSION"),
            "tvs": tvs,
            "requests": v["requests"].as_array().into_iter().flatten().filter(|r| r["state"] == "pending").cloned().collect::<Vec<_>>(),
            "blocks": v["blocks"].clone(),
        })
    })
}

/// Décision sur une demande : accept, refuse, block_tv (adresse + modèle), block_ip.
fn decide(id: &str, what: &str) -> Result<Value, String> {
    let r = with_db(|v| v["requests"].as_array().into_iter().flatten().find(|r| r["id"] == id).cloned()).ok_or("demande introuvable")?;
    let (k, comment, ip, model) = (r["key"].as_str().unwrap_or(""), r["comment"].as_str().unwrap_or(""), r["ip"].as_str().unwrap_or(""), r["model"].as_str().unwrap_or(""));
    let st = match what {
        "accept" => {
            auth::authorize(k, comment)?;
            "accepted"
        }
        "refuse" => "refused",
        "block_tv" | "block_ip" => {
            with_db(|v| {
                v["blocks"].as_array_mut().unwrap().push(json!({"id": rand_hex(8), "kind": if what == "block_ip" { "ip" } else { "ipmodel" }, "ip": ip, "model": model, "name": r["name"], "at": now()}));
            });
            "refused"
        }
        _ => return Err("action inconnue".into()),
    };
    with_db(|v| {
        for x in v["requests"].as_array_mut().unwrap().iter_mut() {
            if x["id"] == id || (what == "block_ip" && x["ip"] == ip && x["state"] == "pending") {
                x["state"] = json!(st);
            }
        }
    });
    println!("panneau : demande de « {comment} » ({ip}) : {what}");
    Ok(json!({"ok": true}))
}

/// Révocation de l'accès d'une TV (sa clé retirée de authorized_keys).
fn revoke(tv: &str) -> Result<Value, String> {
    // toutes les clés de la TV : celle de sa dernière connexion et celles de toutes ses demandes acceptées (une
    // demande refaite crée une nouvelle clé ; avant, les anciennes restaient autorisées)
    let mut ks: Vec<String> = with_db(|v| {
        let mut ks: Vec<String> = v["requests"].as_array().into_iter().flatten().filter(|r| r["tv"] == tv && r["state"] == "accepted").filter_map(|r| r["key"].as_str().map(str::to_owned)).collect();
        ks.extend(v["tvkeys"][tv].as_str().map(str::to_owned));
        ks
    });
    ks.sort();
    ks.dedup();
    if ks.is_empty() {
        return Err("cette TV n'a pas de clé (réseau local)".into());
    }
    for k in &ks {
        auth::revoke(k)?;
    }
    with_db(|v| {
        if let Some(o) = v["tvkeys"].as_object_mut() {
            o.remove(tv);
        }
        for r in v["requests"].as_array_mut().into_iter().flatten() {
            if r["tv"] == tv && r["state"] == "accepted" {
                r["state"] = json!("revoked");
            }
        }
    });
    println!("panneau : accès de la TV {} révoqué", admin::code(tv));
    Ok(json!({"ok": true}))
}
