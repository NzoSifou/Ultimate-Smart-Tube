//! Fil d'abonnements : liste des chaînes via l'API YouTube Data (quota minime),
//! dernières vidéos via les flux RSS publics (sans quota), rafraîchis en tâche de fond.
use crate::acct::{self, Acct};
use crate::yt::agent;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const REFRESH: Duration = Duration::from_secs(10 * 60);
const SUBS_TTL: Duration = Duration::from_secs(6 * 3600);
const KEEP: usize = 400;

#[derive(Clone)]
pub struct Vid {
    pub id: String,
    pub ts: i64,
    pub views: u64,
    pub ch: String,
    pub title: String,
}

#[derive(Default)]
struct Feed {
    subs: Vec<(String, String)>,
    subs_at: Option<Instant>,
    vids: Arc<Vec<Vid>>,
    at: Option<Instant>,
    busy: bool,
    err: Option<String>,
}

static FEEDS: Mutex<Option<HashMap<String, Feed>>> = Mutex::new(None);

fn subs(a: &Acct) -> Result<Vec<(String, String)>, String> {
    let tok = acct::token(a)?;
    let (mut out, mut page) = (Vec::new(), String::new());
    loop {
        let v = acct::api_get(
            &format!("https://www.googleapis.com/youtube/v3/subscriptions?part=snippet&mine=true&maxResults=50&order=alphabetical{page}"),
            &tok,
        )?;
        for it in v["items"].as_array().into_iter().flatten() {
            let s = &it["snippet"];
            if let Some(c) = s["resourceId"]["channelId"].as_str() {
                out.push((c.to_owned(), s["title"].as_str().unwrap_or("").to_owned()));
            }
        }
        match v["nextPageToken"].as_str() {
            Some(t) => page = format!("&pageToken={t}"),
            None => return Ok(out),
        }
    }
}

fn unesc(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&amp;", "&")
}

fn tag<'a>(e: &'a str, t: &str) -> Option<&'a str> {
    let a = e.find(&format!("<{t}>"))? + t.len() + 2;
    let b = e[a..].find(&format!("</{t}>"))? + a;
    Some(&e[a..b])
}

/// "2026-11-16T10:00:03+00:00" -> secondes Unix (UTC)
fn ts(s: &str) -> i64 {
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let (y, m, d) = (n(0, 4), n(5, 7), n(8, 10));
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    days * 86400 + n(11, 13) * 3600 + n(14, 16) * 60 + n(17, 19)
}

fn rss(ch: &str, name: &str) -> Vec<Vid> {
    let r = agent().get(&format!("https://www.youtube.com/feeds/videos.xml?channel_id={ch}")).call();
    let Ok(mut r) = r else { return vec![] };
    if r.status().as_u16() != 200 {
        return vec![];
    }
    let Ok(x) = r.body_mut().read_to_string() else { return vec![] };
    x.split("<entry>")
        .skip(1)
        .filter_map(|e| {
            Some(Vid {
                id: tag(e, "yt:videoId")?.to_owned(),
                ts: ts(tag(e, "published")?),
                views: e.split("views=\"").nth(1).and_then(|s| s.split('"').next()).and_then(|s| s.parse().ok()).unwrap_or(0),
                ch: name.to_owned(),
                title: unesc(tag(e, "title").unwrap_or("")),
            })
        })
        .collect()
}

fn refresh(a: &Acct) -> Result<(), String> {
    let t = Instant::now();
    let need_subs = FEEDS.lock().unwrap().get_or_insert_default().get(&a.id).is_none_or(|f| f.subs_at.is_none_or(|x| x.elapsed() > SUBS_TTL));
    let list = if need_subs {
        let s = subs(a)?;
        let mut g = FEEDS.lock().unwrap();
        let f = g.get_or_insert_default().entry(a.id.clone()).or_default();
        f.subs = s.clone();
        f.subs_at = Some(Instant::now());
        s
    } else {
        FEEDS.lock().unwrap().get_or_insert_default()[&a.id].subs.clone()
    };
    // RSS en parallèle (16 connexions), chaque chaîne donne ses ~15 dernières vidéos
    let next = AtomicUsize::new(0);
    let all = Mutex::new(Vec::with_capacity(list.len() * 15));
    thread::scope(|sc| {
        for _ in 0..16 {
            sc.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((c, n)) = list.get(i) else { break };
                    let v = rss(c, n);
                    all.lock().unwrap().extend(v);
                }
            });
        }
    });
    let mut v = all.into_inner().unwrap();
    v.sort_unstable_by(|a, b| b.ts.cmp(&a.ts));
    v.truncate(KEEP);
    println!("fil « {} » : {} chaînes, {} vidéos en {} ms", a.name, list.len(), v.len(), t.elapsed().as_millis());
    let mut g = FEEDS.lock().unwrap();
    let f = g.get_or_insert_default().entry(a.id.clone()).or_default();
    let ids: Vec<String> = v.iter().take(40).map(|x| x.id.clone()).collect();
    f.vids = Arc::new(v);
    f.at = Some(Instant::now());
    drop(g);
    crate::yt::prefetch(ids);
    Ok(())
}

fn run(a: Acct) {
    let r = refresh(&a);
    if let Err(e) = &r {
        println!("fil « {} » : {e}", a.name);
    }
    if let Some(f) = FEEDS.lock().unwrap().get_or_insert_default().get_mut(&a.id) {
        f.busy = false;
        f.err = r.err();
    }
}

/// Lance un rafraîchissement en arrière-plan (s'il n'y en a pas déjà un).
pub fn kick(id: &str) {
    let Some(a) = acct::accounts().into_iter().find(|a| a.id == id) else { return };
    {
        let mut g = FEEDS.lock().unwrap();
        let f = g.get_or_insert_default().entry(a.id.clone()).or_default();
        if f.busy {
            return;
        }
        f.busy = true;
        f.err = None;
    }
    thread::spawn(move || run(a));
}

/// Boucle de fond : tous les comptes, toutes les 10 minutes.
pub fn background() {
    loop {
        for a in acct::accounts() {
            kick(&a.id);
        }
        thread::sleep(REFRESH);
    }
}

/// Fil du compte : toujours servi depuis le cache (le premier appel attend le premier rafraîchissement).
pub fn get(a: &Acct) -> Result<Arc<Vec<Vid>>, String> {
    let t = Instant::now();
    loop {
        {
            let mut g = FEEDS.lock().unwrap();
            let f = g.get_or_insert_default().entry(a.id.clone()).or_default();
            if f.at.is_some() {
                if f.at.is_some_and(|x| x.elapsed() > REFRESH) && !f.busy {
                    drop(g);
                    kick(&a.id);
                    continue;
                }
                return Ok(f.vids.clone());
            }
            if let Some(e) = &f.err {
                return Err(e.clone());
            }
            if !f.busy {
                drop(g);
                kick(&a.id);
                continue;
            }
        }
        if t.elapsed() > Duration::from_secs(30) {
            return Err("fil pas encore prêt".into());
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod t {
    #[test]
    fn date() {
        assert_eq!(super::ts("2026-11-16T10:00:03+00:00"), 1794823203);
        assert_eq!(super::ts("1970-01-01T00:00:00+00:00"), 0);
    }
    #[test]
    fn rss_reel() {
        // chaîne YouTube officielle « YouTube » (UCBR8-60-B28hp2BmDPdntcQ)
        let v = super::rss("UCBR8-60-B28hp2BmDPdntcQ", "YouTube");
        assert!(!v.is_empty(), "flux RSS vide");
        let x = &v[0];
        println!("{} vidéos ; 1re : {} {} « {} » {} vues", v.len(), x.id, x.ts, x.title, x.views);
        assert_eq!(x.id.len(), 11);
        assert!(x.ts > 1_100_000_000);
    }
}
