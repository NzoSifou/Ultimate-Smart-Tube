//! ut-agent : API home lab pour ultimate-smart-tube.
//!
//! Multi-comptes : chaque TV s'identifie par `dev=<id>` (généré au premier lancement).
//! Un appareil est lié à un compte YouTube (connexion par code, à venir) ; sans compte, mode anonyme.
//!
//! GET /health
//! GET /v1/play?id=<videoId>[&dev=..][&c=av01,vp9,avc1][&h=2160][&fps=60][&hdr=0]
//!     -> texte, une ligne par champ (aucun parseur JSON côté TV) :
//!        t <titre>
//!        d <durée ms>
//!        v <itag> <mime> <codec> <w> <h> <fps> <clen> <url>
//!        a <itag> <mime> <codec> <clen> <url>
mod yt;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Instant;

fn query(path: &str) -> (&str, HashMap<&str, &str>) {
    let (p, q) = path.split_once('?').unwrap_or((path, ""));
    (p, q.split('&').filter_map(|kv| kv.split_once('=')).collect())
}

fn play(q: &HashMap<&str, &str>) -> Result<String, String> {
    let id = q.get("id").filter(|s| s.len() == 11).ok_or("id manquant")?;
    let caps = yt::Caps {
        codecs: q.get("c").unwrap_or(&"av01,vp9,avc1").split(',').map(str::to_owned).collect(),
        max_h: q.get("h").and_then(|s| s.parse().ok()).unwrap_or(2160),
        max_fps: q.get("fps").and_then(|s| s.parse().ok()).unwrap_or(60),
        hdr: q.get("hdr") == Some(&"1"),
    };
    let t = Instant::now();
    let (p, cached) = yt::player(id)?;
    let (v, a) = yt::pick(&p, &caps);
    let (v, a) = (v.ok_or("aucune vidéo compatible")?, a.ok_or("aucune audio")?);
    println!(
        "play {id} dev={} : {}p{} {} + {} ({} ms{})",
        q.get("dev").unwrap_or(&"-"),
        v.h,
        v.fps,
        v.codec,
        a.codec,
        t.elapsed().as_millis(),
        if cached { ", cache" } else { "" }
    );
    Ok(format!(
        "t {}\nd {}\nv {} {} {} {} {} {} {} {}\na {} {} {} {} {}\n",
        p.title.replace('\n', " "),
        p.dur_ms,
        v.itag,
        v.mime,
        v.codec,
        v.w,
        v.h,
        v.fps,
        v.clen,
        v.url,
        a.itag,
        a.mime,
        a.codec,
        a.clen,
        a.url
    ))
}

fn handle(mut s: TcpStream) {
    let _ = s.set_nodelay(true);
    let mut line = String::new();
    let mut rd = BufReader::new(&s);
    if rd.read_line(&mut line).is_err() {
        return;
    }
    // lire tous les en-têtes : fermer avec des octets non lus provoque un RST qui écrase la réponse
    let mut h = String::new();
    while rd.read_line(&mut h).is_ok_and(|n| n > 2) {
        h.clear();
    }
    let (path, q) = query(line.split(' ').nth(1).unwrap_or("/"));
    let r = match path {
        "/health" => Ok("ok".to_owned()),
        "/v1/play" => play(&q),
        _ => Err("route inconnue".to_owned()),
    };
    let (code, body) = match r {
        Ok(b) => ("200 OK", b),
        Err(e) => {
            println!("erreur {path}: {e}");
            ("502 Bad Gateway", format!("e {e}\n"))
        }
    };
    let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn main() {
    let port: u16 = std::env::var("SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(47820);
    let l = TcpListener::bind(("0.0.0.0", port)).unwrap_or_else(|e| panic!("bind port {port}: {e}"));
    println!("ut-agent {} ({})", env!("CARGO_PKG_VERSION"), env!("UT_RUSTC"));
    thread::spawn(yt::warm);
    println!("ut-agent prêt sur le port {port}");
    for s in l.incoming().flatten() {
        thread::spawn(move || handle(s));
    }
}
