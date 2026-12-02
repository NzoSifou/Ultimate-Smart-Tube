//! Préchargement des vidéos « À regarder plus tard » (réglage du serveur « preload » : start ou full).
//!
//! Toutes les 20 min, pour chaque compte, les premières vidéos de sa playlist « À regarder plus tard » sont
//! téléchargées dans data/preload/ dans les formats que ses TV choisiraient (capacités de la dernière lecture,
//! hauteur limitée par « preload_q »). À la lecture, si la vidéo et l'audio choisis pour la TV sont préchargés, le
//! serveur donne à la TV ses propres adresses (http://serveur/v1/pl/…) : démarrage depuis le réseau local. Une
//! vidéo préchargée en partie (début) est complétée à la volée depuis YouTube (le serveur relaie).
use crate::{acct, admin, yt};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::Duration;

const DIR: &str = "data/preload";
/// vidéos de la playlist prises en compte (dans l'ordre de la playlist)
const MAX_VIDEOS: usize = 25;
/// début préchargé (mode « start »)
const START_S: u64 = 120;

/// Capacités de la dernière lecture de chaque compte (formats que ses TV choisissent).
static CAPS: Mutex<Option<HashMap<String, yt::Caps>>> = Mutex::new(None);

pub fn note_caps(acc: &str, c: &yt::Caps) {
    if c.atrack.is_empty() {
        CAPS.lock().unwrap().get_or_insert_default().insert(acc.to_owned(), c.clone());
    }
}

fn path(id: &str, itag: i64) -> String {
    format!("{DIR}/{id}.{itag}")
}

/// Taille déjà téléchargée et taille totale d'un flux préchargé (fichier « .n » : taille totale).
fn have(id: &str, itag: i64) -> Option<(u64, u64)> {
    let got = fs::metadata(path(id, itag)).ok()?.len();
    let tot: u64 = fs::read_to_string(format!("{}.n", path(id, itag))).ok()?.trim().parse().ok()?;
    Some((got, tot))
}

/// Nombre de vidéos préchargées et place occupée (octets).
pub fn stats() -> (usize, u64) {
    let mut ids = std::collections::HashSet::new();
    let mut sz = 0;
    for e in fs::read_dir(DIR).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if !n.ends_with(".n") {
            sz += e.metadata().map(|m| m.len()).unwrap_or(0);
            ids.insert(n.chars().take(11).collect::<String>());
        }
    }
    (ids.len(), sz)
}

pub fn clear() {
    let _ = fs::remove_dir_all(DIR);
}

/// Lecture : la meilleure vidéo et l'audio préchargés que la TV sait lire (au moins le début), à la place de
/// ceux qu'elle aurait eus de YouTube.
pub fn pick<'a>(id: &str, p: &'a yt::Player, c: &yt::Caps) -> Option<(&'a yt::Fmt, &'a yt::Fmt)> {
    if admin::get("preload") == "0" || !c.atrack.is_empty() {
        return None;
    }
    let ok = |f: &yt::Fmt, min: u64| have(id, f.itag).is_some_and(|(g, _)| g >= min);
    let v = p
        .fmts
        .iter()
        .filter(|f| f.mime.starts_with("video/") && c.codecs.iter().any(|x| x == yt::fam(&f.codec)) && yt::qual(f) <= c.max_h && f.fps <= c.max_fps && (c.hdr || !f.hdr) && ok(f, 1 << 20))
        .max_by_key(|f| (yt::qual(f), f.fps))?;
    let a = p.fmts.iter().filter(|f| f.mime.starts_with("audio/") && c.audio.iter().any(|x| f.codec.starts_with(x.as_str())) && ok(f, 64 << 10)).max_by_key(|f| f.br)?;
    Some((v, a))
}

/// Adresses locales d'une vidéo et d'un audio préchargés.
pub fn local(id: &str, v: &yt::Fmt, a: &yt::Fmt, base: &str, ut: &str) -> Option<(String, String)> {
    if base.ends_with("://") {
        return None;
    }
    // date d'accès : les plus anciennes partent en premier quand la place manque
    let _ = fs::write(format!("{DIR}/{id}.t"), admin::unix().to_string());
    // mêmes paramètres que les adresses googlevideo lus par la TV (format du conteneur, taille, itag)
    let u = |f: &yt::Fmt| format!("{base}/v1/pl/{id}/{0}?itag={0}&mime={1}&clen={2}{ut}", f.itag, f.mime.replace('/', "%2F"), f.clen);
    Some((u(v), u(a)))
}

/// Téléchargement d'une plage d'un flux googlevideo dans le fichier (ajout à la suite).
fn fetch(url: &str, file: &str, from: u64, to: u64) -> Result<(), String> {
    let mut f = fs::OpenOptions::new().create(true).append(true).open(file).map_err(|e| e.to_string())?;
    let mut at = from;
    // morceaux de 8 Mo : googlevideo bride les très longues plages
    while at < to {
        let end = (at + (8 << 20)).min(to) - 1;
        let mut r = yt::agent().get(&format!("{url}&range={at}-{end}")).config().timeout_global(Some(Duration::from_secs(120))).build().call().map_err(|e| e.to_string())?;
        if !matches!(r.status().as_u16(), 200 | 206) {
            return Err(format!("http {}", r.status()));
        }
        let b = r.body_mut().with_config().limit(16 << 20).read_to_vec().map_err(|e| e.to_string())?;
        if b.is_empty() {
            return Err("réponse vide".into());
        }
        f.write_all(&b).map_err(|e| e.to_string())?;
        at += b.len() as u64;
    }
    Ok(())
}

/// Précharge une vidéo (début ou totalité).
fn one(id: &str, caps: &yt::Caps, full: bool) -> Result<bool, String> {
    let (p, _) = yt::player(id)?;
    if p.live || p.dur_ms == 0 {
        return Ok(false);
    }
    let (Some(v), Some(a)) = yt::pick(&p, caps) else { return Ok(false) };
    let mut did = false;
    for f in [v, a] {
        if f.clen == 0 {
            continue;
        }
        let want = if full { f.clen } else { (f.clen as u128 * (START_S * 1000) as u128 / p.dur_ms as u128) as u64 + (512 << 10) }.min(f.clen);
        let file = path(id, f.itag);
        let _ = fs::write(format!("{file}.n"), f.clen.to_string());
        let got = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        if got >= want {
            continue;
        }
        fetch(&f.url, &file, got, want)?;
        did = true;
    }
    if did {
        let _ = fs::write(format!("{DIR}/{id}.t"), admin::unix().to_string());
        println!("préchargement : {id} {} ({}p {} + {})", if full { "entière" } else { "début" }, yt::qual(v), v.codec, a.codec);
    }
    Ok(did)
}

/// Place maximale : les vidéos lues (ou préchargées) le moins récemment sont effacées.
fn trim(keep: &std::collections::HashSet<String>) {
    let max = admin::get_u64("preload_gb").max(1) * 1_000_000_000;
    let mut per: HashMap<String, (u64, u64)> = HashMap::new();
    for e in fs::read_dir(DIR).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let id: String = n.chars().take(11).collect();
        let x = per.entry(id.clone()).or_default();
        x.0 += e.metadata().map(|m| m.len()).unwrap_or(0);
        x.1 = fs::read_to_string(format!("{DIR}/{id}.t")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    }
    let mut tot: u64 = per.values().map(|x| x.0).sum();
    let mut v: Vec<_> = per.into_iter().collect();
    // d'abord celles qui ne sont plus dans « À regarder plus tard », puis les plus anciennes
    v.sort_by_key(|(id, x)| (keep.contains(id), x.1));
    for (id, (sz, _)) in v {
        if tot <= max {
            break;
        }
        for e in fs::read_dir(DIR).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with(&id) {
                let _ = fs::remove_file(e.path());
            }
        }
        tot = tot.saturating_sub(sz);
        println!("préchargement : {id} effacée (place)");
    }
}

/// Fil de fond : toutes les 20 min (au démarrage, après 2 min).
pub fn background() {
    std::thread::sleep(Duration::from_secs(120));
    loop {
        let mode = admin::get("preload");
        if mode != "0" {
            let _ = fs::create_dir_all(DIR);
            let full = mode == "full";
            let mut keep = std::collections::HashSet::new();
            for a in acct::accounts() {
                let caps = CAPS.lock().unwrap().get_or_insert_default().get(&a.id).cloned().unwrap_or_else(|| yt::Caps {
                    codecs: vec!["av01".into(), "vp9".into(), "avc1".into()],
                    max_h: 2160,
                    max_fps: 60,
                    hdr: false,
                    audio: vec!["opus".into(), "mp4a".into()],
                    drc: false,
                    atrack: String::new(),
                });
                let caps = match admin::get_u64("preload_q") {
                    0 => caps,
                    q => yt::Caps { max_h: caps.max_h.min(q.max(360) as i64), ..caps },
                };
                let ids: Vec<String> = match crate::home::page(&a, "VLWL") {
                    Ok(s) => s.lines().filter_map(|l| l.strip_prefix("h\t")).filter_map(|l| l.split('\t').next()).filter(|id| id.len() == 11).map(str::to_owned).take(MAX_VIDEOS).collect(),
                    Err(e) => {
                        println!("préchargement : « {} » : À regarder plus tard illisible ({e})", a.name);
                        continue;
                    }
                };
                for id in ids {
                    keep.insert(id.clone());
                    if admin::get("preload") == "0" {
                        break;
                    }
                    if let Err(e) = one(&id, &caps, full) {
                        println!("préchargement : {id} : {e}");
                    }
                    trim(&keep);
                }
            }
            trim(&keep);
        }
        // 20 min, ou tout de suite si le réglage change (activé depuis une TV)
        for _ in 0..40 {
            std::thread::sleep(Duration::from_secs(30));
            if admin::get("preload") != mode {
                break;
            }
        }
    }
}

/// Envoi d'un flux préchargé à la TV : requêtes « GET /v1/pl/<id>/<itag>?…&range=a-b » (comme googlevideo), en
/// gardant la connexion ouverte. Au-delà de la partie préchargée : relais depuis YouTube.
pub fn serve(s: &TcpStream, rd: &mut std::io::BufReader<&TcpStream>, first: &str) {
    let mut line = first.to_owned();
    loop {
        let head = line.starts_with("HEAD ");
        let target = line.split(' ').nth(1).unwrap_or("").to_owned();
        if !target.starts_with("/v1/pl/") {
            return;
        }
        let (p, q) = target.split_once('?').unwrap_or((&target, ""));
        let mut it = p.trim_start_matches("/v1/pl/").split('/');
        let id: String = it.next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(11).collect();
        let itag: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let range = q.split('&').find_map(|kv| kv.strip_prefix("range=")).and_then(|r| r.split_once('-')).and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok())));
        let mut w = s;
        let Some((got, tot)) = (id.len() == 11).then(|| have(&id, itag)).flatten() else {
            let _ = write!(w, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n");
            return;
        };
        let (a, b) = match range {
            Some((a, b)) => (a, b.unwrap_or(tot - 1).min(tot - 1)),
            None => (0, tot - 1),
        };
        if a >= tot {
            let _ = write!(w, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n");
        } else {
            let n = b + 1 - a;
            if write!(w, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {n}\r\nConnection: keep-alive\r\n\r\n").is_err() {
                return;
            }
            if !head && send(&mut w, &id, itag, a, b, got).is_err() {
                return;
            }
        }
        // requête suivante sur la même connexion (en-têtes ignorés)
        line.clear();
        if rd.read_line(&mut line).map_or(true, |n| n == 0) {
            return;
        }
        let mut h = String::new();
        while rd.read_line(&mut h).is_ok_and(|n| n > 2) {
            h.clear();
        }
    }
}

/// Octets a..=b : du fichier tant qu'il les a, puis de YouTube.
fn send(w: &mut &TcpStream, id: &str, itag: i64, a: u64, b: u64, got: u64) -> std::io::Result<()> {
    let mut at = a;
    if at < got {
        let mut f = fs::File::open(path(id, itag))?;
        std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(at))?;
        let mut left = (b + 1).min(got) - at;
        let mut buf = vec![0u8; 256 << 10];
        while left > 0 {
            let m = left.min(buf.len() as u64) as usize;
            let k = f.read(&mut buf[..m])?;
            if k == 0 {
                return Err(std::io::Error::other("fichier tronqué"));
            }
            w.write_all(&buf[..k])?;
            left -= k as u64;
            at += k as u64;
        }
    }
    if at <= b {
        // relais : adresse googlevideo à jour pour ce format
        let url = yt::player(id).ok().and_then(|(p, _)| p.fmts.iter().find(|f| f.itag == itag).map(|f| f.url.clone())).ok_or_else(|| std::io::Error::other("format introuvable"))?;
        let mut r = yt::agent().get(&format!("{url}&range={at}-{b}")).config().timeout_global(Some(Duration::from_secs(600))).build().call().map_err(std::io::Error::other)?;
        let mut rd = r.body_mut().with_config().limit(u64::MAX).reader();
        let mut buf = vec![0u8; 256 << 10];
        let mut left = b + 1 - at;
        while left > 0 {
            let m = left.min(buf.len() as u64) as usize;
            let k = rd.read(&mut buf[..m])?;
            if k == 0 {
                return Err(std::io::Error::other("relais interrompu"));
            }
            w.write_all(&buf[..k])?;
            left -= k as u64;
        }
    }
    Ok(())
}
