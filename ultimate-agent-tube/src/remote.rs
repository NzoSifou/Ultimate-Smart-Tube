//! Pilotage des TV depuis le panneau d'administration : chaque TV attend ses commandes (attente longue,
//! /v1/tv/poll) et envoie son état (/v1/tv/state : réglages de chaque profil, schéma des Paramètres, profils).
//!
//! Commandes (une par ligne, champs séparés par des tabulations) :
//!   state                      renvoyer l'état
//!   set <profil> <clé> <valeur>  réglage d'un profil
//!   act <profil> <action>      action des Paramètres (sauvegarder, restaurer, effacer les positions…)
//!   pin <profil> <code>        code de verrouillage (vide : retiré)
//!   del <profil>               profil supprimé de la TV
//!   add                        ajout d'un compte (écran du code sur la TV)
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

// ---------- évènements du panneau (temps réel) ----------

/// Version des données du panneau : augmentée à chaque changement (état d'une TV, TV en ligne / hors ligne,
/// demande d'accès…) ; le panneau attend la suivante (/api/events) puis relit ce qui a changé.
static EVV: Mutex<u64> = Mutex::new(1);
static EVC: Condvar = Condvar::new();

pub fn bump() {
    *EVV.lock().unwrap() += 1;
    EVC.notify_all();
}

/// Attente d'une version différente de `v` (25 s au plus) : la version courante.
pub fn wait(v: u64) -> u64 {
    let end = Instant::now() + Duration::from_secs(25);
    let mut g = EVV.lock().unwrap();
    while *g == v {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        g = EVC.wait_timeout(g, left).unwrap().0;
    }
    *g
}

/// Surveillance (toutes les 500 ms) : TV apparue, en ligne ou hors ligne -> évènement.
pub fn watch() {
    let mut last = String::new();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let mut sig: Vec<String> = crate::admin::tvs_list().into_iter().map(|t| format!("{}:{}:{}", t.0, t.3, online(&t.0))).collect();
        sig.sort();
        let sig = sig.join(",");
        if sig != last {
            if !last.is_empty() {
                bump();
            }
            last = sig;
        }
    }
}

#[derive(Default)]
struct Tv {
    state: Value,
    /// état reçu (unix), dernière attente de la TV (unix)
    at: u64,
    poll: u64,
    q: Vec<String>,
    /// attente de commandes en cours (la TV est là)
    waiting: bool,
}

static TVS: Mutex<Option<HashMap<String, Tv>>> = Mutex::new(None);
static CV: Condvar = Condvar::new();

fn tv_of(hdr: &str) -> Result<String, String> {
    if !crate::admin::trusted(hdr) {
        return Err("TV non reconnue".into());
    }
    Ok(hdr.split(' ').next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect())
}

/// Attente des commandes de la TV (25 s au plus) : les commandes en attente, sinon rien.
pub fn poll(hdr: &str) -> Result<String, String> {
    let tv = tv_of(hdr)?;
    let end = Instant::now() + Duration::from_secs(25);
    let mut g = TVS.lock().unwrap();
    loop {
        let t = g.get_or_insert_default().entry(tv.clone()).or_default();
        t.poll = crate::admin::unix();
        t.waiting = false;
        // premier contact depuis le démarrage du serveur : l'état est demandé
        if t.state.is_null() && t.at == 0 {
            t.at = 1;
            return Ok("state\n".into());
        }
        if !t.q.is_empty() {
            return Ok(t.q.drain(..).map(|l| l + "\n").collect());
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        t.waiting = true;
        g = CV.wait_timeout(g, left).unwrap().0;
    }
    if let Some(t) = g.get_or_insert_default().get_mut(&tv) {
        t.waiting = false;
        t.poll = crate::admin::unix();
    }
    Ok(String::new())
}

/// État envoyé par la TV (JSON).
pub fn state(hdr: &str, body: &str) -> Result<String, String> {
    let tv = tv_of(hdr)?;
    let v: Value = serde_json::from_str(body).map_err(|e| {
        println!("TV {} : état illisible ({e}, {} octets)", crate::admin::code(&tv), body.len());
        "état illisible".to_owned()
    })?;
    println!(
        "TV {} : état reçu ({} octets, {} profil(s), {} catégorie(s) de réglages)",
        crate::admin::code(&tv),
        body.len(),
        v["profiles"].as_array().map_or(0, Vec::len),
        v["schema"].as_array().map_or(0, Vec::len)
    );
    let mut g = TVS.lock().unwrap();
    let t = g.get_or_insert_default().entry(tv).or_default();
    t.state = v;
    t.at = crate::admin::unix();
    drop(g);
    bump();
    Ok("ok\n".into())
}

/// TV en attente de commandes (en ligne) ?
/// En ligne : attente en cours, ou terminée il y a moins de 5 s (la TV en relance une aussitôt).
fn is_on(t: &Tv) -> bool {
    t.waiting || crate::admin::unix().saturating_sub(t.poll) < 5
}

pub fn online(tv: &str) -> bool {
    TVS.lock().unwrap().get_or_insert_default().get(tv).is_some_and(is_on)
}

/// Pour le panneau : état connu de la TV.
pub fn get(tv: &str) -> Value {
    let mut g = TVS.lock().unwrap();
    match g.get_or_insert_default().get(tv) {
        Some(t) => json!({"online": is_on(t), "at": t.at, "queued": t.q.len(), "state": t.state}),
        None => json!({"online": false, "at": 0, "queued": 0, "state": null}),
    }
}

fn field(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        x => x.to_string(),
    };
    s.chars().filter(|c| !c.is_control()).take(4000).collect()
}

/// Commande du panneau pour une TV : mise en file, la TV la reçoit aussitôt (attente en cours) ou à son retour.
pub fn command(b: &Value) -> Result<Value, String> {
    let tv = field(&b["id"]);
    if tv.is_empty() {
        return Err("TV manquante".into());
    }
    let dev = field(&b["dev"]);
    let ok_dev = || if !dev.is_empty() && dev.len() <= 64 && dev.bytes().all(|c| c.is_ascii_alphanumeric()) { Ok(dev.clone()) } else { Err("profil invalide".to_owned()) };
    let line = match b["op"].as_str().unwrap_or("") {
        "state" => "state".to_owned(),
        "set" => {
            let k = field(&b["key"]);
            if k.is_empty() || k.len() > 40 || !k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return Err("réglage invalide".into());
            }
            format!("set\t{}\t{k}\t{}", ok_dev()?, field(&b["val"]))
        }
        "act" => {
            let a = b["act"].as_u64().ok_or("action invalide")?;
            format!("act\t{}\t{a}", ok_dev()?)
        }
        "pin" => {
            let p = field(&b["pin"]);
            if !p.is_empty() && (p.len() != 4 || !p.bytes().all(|c| c.is_ascii_digit())) {
                return Err("le code doit faire 4 chiffres".into());
            }
            format!("pin\t{}\t{p}", ok_dev()?)
        }
        "del" => format!("del\t{}", ok_dev()?),
        "add" => "add".to_owned(),
        _ => return Err("commande inconnue".into()),
    };
    let mut g = TVS.lock().unwrap();
    let t = g.get_or_insert_default().entry(tv.clone()).or_default();
    if t.q.len() >= 50 {
        return Err("trop de commandes en attente pour cette TV".into());
    }
    println!("panneau : TV {} : {}", crate::admin::code(&tv), line.split('\t').next().unwrap_or(""));
    t.q.push(line);
    CV.notify_all();
    drop(g);
    bump();
    Ok(json!({"ok": true}))
}
