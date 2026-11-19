//! Return YouTube Dislike : nombre de « Je n'aime pas » masqué par YouTube, estimé par returnyoutubedislikeapi.com
//! (votes des utilisateurs de l'extension + anciennes données publiques). Cache 10 min.
use crate::yt::agent;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static CACHE: Mutex<Option<HashMap<String, (Instant, u64)>>> = Mutex::new(None);

pub fn dislikes(id: &str) -> Option<u64> {
    if let Some((t, d)) = CACHE.lock().unwrap().get_or_insert_default().get(id) {
        if t.elapsed() < Duration::from_secs(600) {
            return Some(*d);
        }
    }
    let mut r = agent().get(&format!("https://returnyoutubedislikeapi.com/votes?videoId={id}")).call().ok()?;
    if r.status().as_u16() != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()?;
    let d = v["dislikes"].as_u64()?;
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 5000 {
        m.clear();
    }
    m.insert(id.to_owned(), (Instant::now(), d));
    Some(d)
}
