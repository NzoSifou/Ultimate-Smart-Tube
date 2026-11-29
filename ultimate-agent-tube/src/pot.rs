//! Client facultatif du générateur bgutil : récupère et met en cache les jetons PO.
use crate::{admin, yt};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static CACHE: Mutex<Option<HashMap<String, (String, Instant)>>> = Mutex::new(None);

fn base() -> Option<String> {
    let s = admin::get("pot_url");
    let s = s.trim().trim_end_matches('/');
    (!s.is_empty()).then(|| s.to_owned())
}

/// Renvoie un jeton encore valable, ou en demande un au serveur bgutil configuré.
pub fn token(binding: &str) -> Option<String> {
    if binding.is_empty() {
        return None;
    }
    let base = base()?;
    if let Some((token, expiry)) = CACHE.lock().unwrap().get_or_insert_default().get(binding) {
        if *expiry > Instant::now() + Duration::from_secs(600) {
            return Some(token.clone());
        }
    }
    let result = (|| -> Result<(String, Duration), String> {
        let mut r = yt::agent()
            .post(&format!("{base}/get_pot"))
            .header("Content-Type", "application/json")
            .send(json!({"content_binding": binding}).to_string())
            .map_err(|e| e.to_string())?;
        let s = r.body_mut().with_config().limit(1 << 20).read_to_string().map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        let token = v["poToken"].as_str().or_else(|| v["po_token"].as_str()).filter(|s| !s.is_empty()).ok_or_else(|| v["error"].as_str().unwrap_or("jeton absent de la réponse").to_owned())?.to_owned();
        let ttl = v["expiresAt"].as_str().or_else(|| v["expires_at"].as_str()).and_then(expiration)
            .map(|n| Duration::from_secs(n.saturating_sub(crate::history::unix_now().max(0) as u64)))
            .unwrap_or(Duration::from_secs(6 * 3600));
        Ok((token, ttl))
    })();
    match result {
        Ok((token, ttl)) => {
            println!("jeton PO obtenu ({} caractères, valable {} min)", token.len(), ttl.as_secs() / 60);
            CACHE.lock().unwrap().get_or_insert_default().insert(binding.to_owned(), (token.clone(), Instant::now() + ttl));
            Some(token)
        }
        Err(e) => {
            println!("jeton PO : {e}");
            None
        }
    }
}

/// Convertit l'heure ISO 8601 renvoyée par bgutil en durée restante.
fn expiration(s: &str) -> Option<u64> {
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let time = time.trim_end_matches('Z').split(['.', '+', '-']).next()?;
    let mut t = time.split(':').map(|n| n.parse::<i64>().ok());
    let (h, min, sec) = (t.next()??, t.next()??, t.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    let epoch = days * 86400 + h * 3600 + min * 60 + sec;
    Some(epoch.max(0) as u64)
}

/// Oublie un jeton après un refus afin que le prochain essai en demande un neuf.
pub fn drop_token(binding: &str) {
    if let Some(cache) = CACHE.lock().unwrap().as_mut() {
        cache.remove(binding);
    }
}

/// Nombre de jetons actuellement conservés en mémoire.
pub fn count() -> usize {
    CACHE.lock().unwrap().as_ref().map_or(0, HashMap::len)
}
