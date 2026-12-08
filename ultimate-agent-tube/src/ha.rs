//! Home Assistant.
//!
//! Intégration « Ultimate Smart Tube » (custom_components/ultimate_smart_tube, installée par HACS) : un lecteur
//! multimédia par TV. Elle lit l'état de toutes les TV (/v1/ha/tvs?key=<ha_key>&v=<version>, attente longue) et
//! les commande (/v1/ha/cmd?key=…&tv=<id>&do=play|pause|stop|next|prev|open|seek|vol&arg=…).
//!
//! Commandes simples (automatisations, rest_command) : GET ou POST /v1/ha?key=<ha_key>&do=pause|play|stop|next|prev|open
//! &tv=<nom de code, nom défini dans admins.txt, ou all>[&id=<vidéo>] (ha_key : data/server.txt, créée au premier
//! démarrage). Exemple : la sonnette met en pause toutes les TV (…/v1/ha?key=…&do=pause&tv=all).
use crate::admin;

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

/// Clé de Home Assistant vérifiée.
pub fn key_ok(key: &str) -> Result<(), String> {
    let k = admin::get("ha_key");
    if k.is_empty() || key != k { Err("clé Home Assistant invalide".into()) } else { Ok(()) }
}

/// Commande de Home Assistant pour une ou plusieurs TV.
pub fn cmd(key: &str, act: &str, tv: &str, id: &str) -> Result<String, String> {
    key_ok(key)?;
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
