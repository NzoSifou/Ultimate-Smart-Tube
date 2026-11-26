//! Home Assistant, dans les deux sens.
//!
//! TV → Home Assistant : chaque changement de lecture d'une TV (lecture, pause, arrêt) est envoyé au webhook
//! de Home Assistant (data/server.txt : ha_url = http://homeassistant.local:8123, ha_webhook = identifiant du
//! webhook) : {"tv", "tv_name", "state": playing|paused|stopped, "video", "title"}. Exemple d'automatisation :
//! lumières tamisées sur « playing », rallumées sur « paused » / « stopped ».
//!
//! Home Assistant → TV : GET ou POST /v1/ha?key=<ha_key>&do=pause|play|stop|next|prev|open&tv=<nom de code,
//! nom défini dans admins.txt, ou all>[&id=<vidéo>] (ha_key : data/server.txt, créée au premier démarrage).
//! Exemple : la sonnette met en pause toutes les TV (rest_command vers …/v1/ha?key=…&do=pause&tv=all).
use crate::admin;
use serde_json::json;
use std::time::Duration;

/// Clé des commandes de Home Assistant (créée au premier démarrage).
pub fn init() {
    if admin::get("ha_key").is_empty() {
        let mut k = String::new();
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(7);
        let mut x = (t as u64) ^ 0x9e37_79b9_7f4a_7c15 ^ (std::process::id() as u64) << 32;
        for _ in 0..24 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            k.push(b"abcdefghjkmnpqrstuvwxyz23456789"[(x % 31) as usize] as char);
        }
        let _ = admin::set_raw("ha_key", &k);
        println!("Home Assistant : clé des commandes créée (ha_key dans data/server.txt)");
    }
}

/// Changement de lecture d'une TV : transmis au webhook de Home Assistant s'il est configuré.
pub fn state(tvh: &str, dev: &str, v: &str, st: i32) {
    let (url, hook) = (admin::get("ha_url"), admin::get("ha_webhook"));
    if url.is_empty() || hook.is_empty() {
        return;
    }
    let tv: String = tvh.split(' ').next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let name = crate::link::tv_label(dev);
    let state = match st {
        1 => "playing",
        2 => "paused",
        3 => "buffering",
        _ => "stopped",
    };
    let v = v.to_owned();
    std::thread::spawn(move || {
        let title = if v.len() == 11 { crate::yt::player(&v).map(|p| p.0.title).unwrap_or_default() } else { String::new() };
        let body = json!({"tv": admin::code(&tv), "tv_name": name, "state": state, "video": v, "title": title});
        let r = crate::yt::agent()
            .post(&format!("{}/api/webhook/{hook}", url.trim_end_matches('/')))
            .config()
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .header("Content-Type", "application/json")
            .send(body.to_string());
        if let Err(e) = r {
            println!("Home Assistant : webhook injoignable ({e})");
        }
    });
}

/// Commande de Home Assistant pour une ou plusieurs TV.
pub fn cmd(key: &str, act: &str, tv: &str, id: &str) -> Result<String, String> {
    let k = admin::get("ha_key");
    if k.is_empty() || key != k {
        return Err("clé Home Assistant invalide".into());
    }
    let c = match act {
        "open" if id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') => format!("p\t{id}\t0\t\t{id}"),
        "play" | "pause" | "next" | "prev" | "stop" => act.to_owned(),
        _ => return Err("commande inconnue (pause, play, stop, next, prev, open)".into()),
    };
    let devs = admin::devs_of(tv);
    if devs.is_empty() {
        return Err(format!("TV inconnue : {tv}"));
    }
    let n = devs.iter().filter(|d| crate::cast::push_cmd(d, &c).is_ok()).count();
    println!("Home Assistant : « {act} » pour {tv} ({n} TV)");
    if n == 0 {
        return Err("aucune de ces TV n'a l'appli ouverte".into());
    }
    Ok(format!("ok {n}\n"))
}
