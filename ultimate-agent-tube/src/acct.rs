//! Comptes YouTube (multi-comptes) : OAuth « appareil » avec le client du projet Google Cloud de l'utilisateur.
//!
//! - secrets/google_oauth.json : JSON téléchargé depuis la console (client « TV et appareils à saisie limitée »)
//! - data/accounts.json        : { "devices": {dev: compte}, "accounts": {compte: {name, refresh}} }
//!
//! Un compte = une chaîne YouTube (id UC...). Plusieurs TV peuvent partager un compte ; chaque TV a son propre dev.
use crate::yt::agent;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

// Accès YouTube complet, autorisé explicitement par l'utilisateur : l'API interne (accueil recommandé)
// refuse youtube.readonly. Le serveur ne fait que lire (accueil, abonnements) ; rien n'est publié ni modifié.
const SCOPE: &str = "https://www.googleapis.com/auth/youtube";
const DB_PATH: &str = "data/accounts.json";

#[derive(Clone)]
pub struct Acct {
    pub id: String,
    pub name: String,
    refresh: String,
}

#[derive(Default)]
struct Db {
    dev: HashMap<String, String>,
    acc: HashMap<String, Acct>,
}

enum Pend {
    Wait { code: String, url: String, until: Instant },
    Ok(String),
    Fail(String),
}

static DB: Mutex<Option<Db>> = Mutex::new(None);
static TOK: Mutex<Option<HashMap<String, (String, Instant)>>> = Mutex::new(None);
static PEND: Mutex<Option<HashMap<String, Pend>>> = Mutex::new(None);

fn client() -> Result<(String, String), String> {
    let s = fs::read_to_string("secrets/google_oauth.json").map_err(|_| "secrets/google_oauth.json absent (voir README)".to_owned())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let c = if v["installed"].is_object() { &v["installed"] } else if v["web"].is_object() { &v["web"] } else { &v };
    match (c["client_id"].as_str(), c["client_secret"].as_str()) {
        (Some(i), Some(s)) => Ok((i.to_owned(), s.to_owned())),
        _ => Err("google_oauth.json : client_id/client_secret introuvables".into()),
    }
}

fn with_db<R>(f: impl FnOnce(&mut Db) -> R) -> R {
    let mut g = DB.lock().unwrap();
    if g.is_none() {
        let mut db = Db::default();
        if let Ok(v) = fs::read_to_string(DB_PATH).map_err(|_| ()).and_then(|s| serde_json::from_str::<Value>(&s).map_err(|_| ())) {
            for (d, a) in v["devices"].as_object().into_iter().flatten() {
                if let Some(a) = a.as_str() {
                    db.dev.insert(d.clone(), a.to_owned());
                }
            }
            for (id, a) in v["accounts"].as_object().into_iter().flatten() {
                db.acc.insert(id.clone(), Acct { id: id.clone(), name: a["name"].as_str().unwrap_or("").to_owned(), refresh: a["refresh"].as_str().unwrap_or("").to_owned() });
            }
        }
        *g = Some(db);
    }
    f(g.as_mut().unwrap())
}

fn save(db: &Db) {
    let accs: serde_json::Map<String, Value> = db.acc.values().map(|a| (a.id.clone(), json!({"name": a.name, "refresh": a.refresh}))).collect();
    let v = json!({"devices": db.dev, "accounts": accs});
    let _ = fs::create_dir_all("data");
    // écriture atomique : fichier temporaire puis renommage
    if fs::write("data/accounts.json.tmp", serde_json::to_string_pretty(&v).unwrap()).is_ok() {
        let _ = fs::rename("data/accounts.json.tmp", DB_PATH);
    }
}

fn post_form(url: &str, form: &[(&str, &str)]) -> Result<Value, String> {
    let mut r = agent().post(url).send_form(form.iter().copied()).map_err(|e| e.to_string())?;
    let s = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

pub fn api_get(url: &str, tok: &str) -> Result<Value, String> {
    // sans jeton (invité) : clé d'API du projet (contenus publics)
    let mut r = if tok.is_empty() {
        let key = fs::read_to_string("secrets/api_key.txt").map(|k| k.trim().to_owned()).unwrap_or_default();
        agent().get(&format!("{url}{}key={key}", if url.contains('?') { '&' } else { '?' })).call()
    } else {
        agent().get(url).header("Authorization", &format!("Bearer {tok}")).call()
    }
    .map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    let s = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    if st >= 400 {
        return Err(format!("API {st} : {}", v["error"]["message"].as_str().unwrap_or(&s)));
    }
    Ok(v)
}

/// Démarre une connexion pour la TV `dev` : renvoie (code à saisir, URL, secondes de validité).
pub fn login_start(dev: &str) -> Result<(String, String, u64), String> {
    let (cid, csec) = client()?;
    let v = post_form("https://oauth2.googleapis.com/device/code", &[("client_id", &cid), ("scope", SCOPE)])?;
    let (Some(dc), Some(uc)) = (v["device_code"].as_str(), v["user_code"].as_str()) else {
        return Err(format!("device/code : {}", v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("?")));
    };
    let url = v["verification_url"].as_str().or(v["verification_uri"].as_str()).unwrap_or("https://www.google.com/device").to_owned();
    let exp = v["expires_in"].as_u64().unwrap_or(1800);
    let iv = v["interval"].as_u64().unwrap_or(5);
    PEND.lock().unwrap().get_or_insert_default().insert(dev.to_owned(), Pend::Wait { code: uc.to_owned(), url: url.clone(), until: Instant::now() + Duration::from_secs(exp) });
    let (dev, dc) = (dev.to_owned(), dc.to_owned());
    thread::spawn(move || {
        let r = poll(&cid, &csec, &dc, iv, exp);
        let p = match r {
            Ok(name) => Pend::Ok(name),
            Err(e) => Pend::Fail(e),
        };
        PEND.lock().unwrap().get_or_insert_default().insert(dev.clone(), p);
    });
    Ok((uc.to_owned(), url, exp))
}

/// Attend que l'utilisateur saisisse le code, puis enregistre le compte et lie la TV.
fn poll(cid: &str, csec: &str, dc: &str, mut iv: u64, exp: u64) -> Result<String, String> {
    let until = Instant::now() + Duration::from_secs(exp);
    let mut net_fails = 0;
    while Instant::now() < until {
        thread::sleep(Duration::from_secs(iv));
        // erreur réseau passagère : on réessaie (sinon le code serait perdu alors que la personne l'a validé)
        let v = match post_form(
            "https://oauth2.googleapis.com/token",
            &[("client_id", cid), ("client_secret", csec), ("device_code", dc), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")],
        ) {
            Ok(v) => v,
            Err(e) if net_fails < 10 => {
                net_fails += 1;
                println!("connexion par code : jeton pas encore lu ({e}), nouvel essai");
                continue;
            }
            Err(e) => return Err(e),
        };
        match v["error"].as_str() {
            Some("authorization_pending") => continue,
            Some("slow_down") => {
                iv += 5;
                continue;
            }
            Some(e) => return Err(format!("{e} : {}", v["error_description"].as_str().unwrap_or(""))),
            None => {}
        }
        let (Some(at), Some(rt)) = (v["access_token"].as_str(), v["refresh_token"].as_str()) else {
            return Err("réponse sans jeton".into());
        };
        // compte : sa chaîne YouTube ; sans chaîne (ou API indisponible), son identité Google (accounts_list)
        let me = api_get("https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true", at);
        let ch = me.as_ref().ok().and_then(|m| m["items"][0]["id"].as_str().map(|id| (id.to_owned(), m["items"][0]["snippet"]["title"].as_str().unwrap_or("?").to_owned())));
        let (id, name) = match ch {
            Some(x) => x,
            None => {
                let why = me.err().unwrap_or_else(|| "pas de chaîne YouTube".into());
                let i = crate::home::ids_with_token(at).map_err(|e| format!("compte introuvable ({why} ; {e})"))?;
                let id = i.chans.first().cloned().or_else(|| i.gaia.map(|g| format!("G{g}"))).ok_or(format!("compte introuvable ({why})"))?;
                let name = i.name.or(i.email).unwrap_or_else(|| "Compte".into());
                println!("connexion par code : « {name} » sans chaîne lue par l'API ({why}), identifiant {id}");
                (id, name)
            }
        };
        let ttl = v["expires_in"].as_u64().unwrap_or(3600);
        TOK.lock().unwrap().get_or_insert_default().insert(id.clone(), (at.to_owned(), Instant::now() + Duration::from_secs(ttl.saturating_sub(120))));
        return Ok(format!("{id}\t{name}\t{rt}"));
    }
    Err("code expiré".into())
}

/// État de connexion d'une TV : "pending <code> <url>", "ok <nom>", "fail <raison>", "none".
pub fn login_status(dev: &str) -> String {
    let mut pg = PEND.lock().unwrap();
    let pm = pg.get_or_insert_default();
    match pm.get(dev) {
        Some(Pend::Wait { code, url, until }) if *until > Instant::now() => return format!("pending {code} {url}"),
        Some(Pend::Ok(v)) => {
            // le thread de sondage a fini : on enregistre le compte et la liaison
            let mut it = v.splitn(3, '\t');
            let (id, name, rt) = (it.next().unwrap_or("").to_owned(), it.next().unwrap_or("").to_owned(), it.next().unwrap_or("").to_owned());
            pm.remove(dev);
            drop(pg);
            with_db(|db| {
                db.acc.insert(id.clone(), Acct { id: id.clone(), name: name.clone(), refresh: rt });
                db.dev.insert(dev.to_owned(), id.clone());
                save(db);
            });
            println!("compte « {name} » ({id}) lié à la TV {dev}");
            crate::feed::kick(&id);
            return format!("ok {name}");
        }
        Some(Pend::Fail(e)) => {
            let e = e.clone();
            pm.remove(dev);
            println!("connexion par code refusée pour la TV {dev} : {e}");
            return format!("fail {e}");
        }
        Some(Pend::Wait { .. }) => {
            pm.remove(dev);
            return "fail code expiré".into();
        }
        None => {}
    }
    drop(pg);
    match account_of(dev) {
        Some(a) => format!("ok {}", a.name),
        None => "none".into(),
    }
}

/// Retire le compte de la TV. Compte présent sur aucune autre TV (ni profil) : oublié, avec sa session web
/// (cookies d'un compte de passage : rien n'est gardé ni renouvelé sur le serveur).
pub fn logout(dev: &str) {
    let gone = with_db(|db| {
        let a = db.dev.remove(dev);
        let gone = a.filter(|a| a != GUEST && !db.dev.values().any(|x| x == a));
        if let Some(a) = &gone {
            db.acc.remove(a);
        }
        save(db);
        gone
    });
    if let Some(a) = gone {
        TOK.lock().unwrap().get_or_insert_default().remove(&a);
        println!("compte {a} retiré de sa dernière TV : oublié");
        crate::history::forget_account(&a);
    }
}

pub fn account_of(dev: &str) -> Option<Acct> {
    with_db(|db| match db.dev.get(dev).map(String::as_str) {
        // « Regarder en tant qu'invité » : pas de compte Google, contenus publics seulement
        Some(GUEST) => Some(Acct { id: GUEST.into(), name: "Invité".into(), refresh: String::new() }),
        Some(a) => db.acc.get(a).cloned(),
        None => None,
    })
}

/// Identifiant du « compte » invité.
pub const GUEST: &str = "guest";

/// TV (profil) en invité.
pub fn set_guest(dev: &str) {
    with_db(|db| {
        db.dev.insert(dev.to_owned(), GUEST.into());
        save(db);
    });
    println!("TV {dev} : invité");
}

pub fn accounts() -> Vec<Acct> {
    with_db(|db| db.acc.values().cloned().collect())
}

/// Jeton d'accès valide pour un compte (renouvelé via le refresh token si besoin).
pub fn token(a: &Acct) -> Result<String, String> {
    // invité : pas de jeton (appels anonymes, ou clé d'API pour l'API officielle)
    if a.id == GUEST {
        return Ok(String::new());
    }
    if let Some((t, exp)) = TOK.lock().unwrap().get_or_insert_default().get(&a.id) {
        if *exp > Instant::now() {
            return Ok(t.clone());
        }
    }
    let (cid, csec) = client()?;
    let v = post_form("https://oauth2.googleapis.com/token", &[("client_id", &cid), ("client_secret", &csec), ("refresh_token", &a.refresh), ("grant_type", "refresh_token")])?;
    let Some(t) = v["access_token"].as_str() else {
        return Err(format!("renouvellement du jeton refusé : {}", v["error"].as_str().unwrap_or("?")));
    };
    let ttl = v["expires_in"].as_u64().unwrap_or(3600);
    TOK.lock().unwrap().get_or_insert_default().insert(a.id.clone(), (t.to_owned(), Instant::now() + Duration::from_secs(ttl.saturating_sub(120))));
    Ok(t.to_owned())
}
