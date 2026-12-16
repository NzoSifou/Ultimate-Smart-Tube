//! ut-agent : API home lab pour ultimate-smart-tube.
//!
//! Multi-comptes : chaque TV s'identifie par `dev=<id>` (généré au premier lancement).
//! Une TV est liée à un compte YouTube (connexion par code) ; sans compte, lecture anonyme.
//!
//! GET /health
//! GET /v1/play?id=<videoId>[&dev=..][&c=av01,vp9,avc1][&h=2160][&fps=60][&hdr=0][&ac=opus,mp4a]
//!     -> texte, une ligne par champ (aucun parseur JSON côté TV) :
//!        t <titre> / d <durée ms>
//!        v <itag> <mime> <codec> <w> <h> <fps> <clen> <url>
//!        a <itag> <mime> <codec> <clen> <url>
//! GET /v1/login/start?dev=..   -> "c <code>", "u <url>", "x <secondes>" (code à saisir sur l'URL)
//! GET /v1/login/status?dev=..  -> "s pending <code> <url>" | "s ok <nom>" | "s fail <raison>" | "s none"
//! GET /v1/logout?dev=..
//! GET /v1/subs?dev=..[&n=100]  -> une ligne par vidéo : f TAB id TAB unix TAB vues TAB chaîne TAB titre
//! GET /v1/thumb?id=..          -> JPEG 320x180 (cache)
//! Erreur : "e <message>"
mod acct;
mod admin;
mod access;
mod auth;
mod api;
mod feed;
mod home;
mod cast;
mod chapters;
mod chat;
mod lyrics;
mod dearrow;
mod endscreen;
mod ha;
mod history;
mod link;
mod preload;
mod prefs;
mod remote;
mod pot;
mod ryd;
mod sponsor;
mod yt;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

fn query(path: &str) -> (&str, HashMap<&str, &str>) {
    let (p, q) = path.split_once('?').unwrap_or((path, ""));
    (p, q.split('&').filter_map(|kv| kv.split_once('=')).collect())
}

fn dev<'a>(q: &HashMap<&str, &'a str>) -> Result<&'a str, String> {
    q.get("dev")
        .copied()
        .filter(|d| !d.is_empty() && d.len() <= 64 && d.bytes().all(|b| b.is_ascii_alphanumeric()))
        .ok_or_else(|| "dev manquant".to_owned())
}

/// Notes de la version publiée : celles de sa release GitHub (modifiables après coup sur GitHub) pour une version
/// officielle, avec le jeton GitHub du serveur (ACCESS_TOKEN, dépôt de GIT_ADDRESS) ; sinon dist/changelog.txt.
/// Gardées 10 min.
fn changelog() -> String {
    static C: std::sync::Mutex<Option<(std::time::Instant, String, String)>> = std::sync::Mutex::new(None);
    let file = std::fs::read_to_string("dist/changelog.txt").unwrap_or_default();
    let ver = std::fs::read_to_string("dist/version.txt").ok().and_then(|v| v.split_whitespace().nth(1).map(str::to_owned)).unwrap_or_default();
    let tok = std::env::var("ACCESS_TOKEN").or_else(|_| std::env::var("GITHUB_TOKEN")).unwrap_or_default();
    let repo = std::env::var("GIT_ADDRESS").ok().and_then(|g| g.trim_end_matches(".git").split("github.com/").nth(1).map(str::to_owned)).unwrap_or_default();
    if ver.is_empty() || ver.contains("-dev") || tok.is_empty() || repo.split('/').count() != 2 {
        return file;
    }
    if let Some((t, v, b)) = C.lock().unwrap().clone() {
        if v == ver && t.elapsed().as_secs() < 600 {
            return b;
        }
    }
    let body = (|| -> Option<String> {
        let mut r = yt::agent()
            .get(&format!("https://api.github.com/repos/{repo}/releases/tags/v{ver}"))
            .header("Authorization", &format!("Bearer {tok}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "ultimate-agent-tube")
            .call()
            .ok()?;
        if r.status().as_u16() != 200 {
            return None;
        }
        let v: serde_json::Value = serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()?;
        v["body"].as_str().map(|b| b.replace("
", "
")).filter(|b| !b.trim().is_empty())
    })();
    let b = body.unwrap_or(file);
    *C.lock().unwrap() = Some((std::time::Instant::now(), ver, b.clone()));
    b
}

fn acct_of(q: &HashMap<&str, &str>) -> Result<acct::Acct, String> {
    acct::account_of(dev(q)?).ok_or_else(|| "TV non connectée à un compte".to_owned())
}

fn vid<'a>(q: &HashMap<&str, &'a str>) -> Result<&'a str, String> {
    q.get("id").copied().filter(|s| s.len() == 11 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).ok_or_else(|| "id manquant".to_owned())
}

fn chan<'a>(q: &HashMap<&str, &'a str>) -> Result<&'a str, String> {
    q.get("ch").copied().filter(|s| s.len() == 24 && s.starts_with("UC") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).ok_or_else(|| "chaîne manquante".to_owned())
}

/// Décodage des paramètres d'URL (%XX en UTF-8, + = espace).
fn pct(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
        match b[i] {
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => {
                    o.push(h << 4 | l);
                    i += 3;
                    continue;
                }
                _ => o.push(b'%'),
            },
            b'+' => o.push(b' '),
            c => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

/// Paramètre d'une adresse googlevideo.
fn url_arg<'a>(u: &'a str, k: &str) -> Option<&'a str> {
    u.split(['?', '&']).find_map(|kv| kv.strip_prefix(k).and_then(|r| r.strip_prefix('=')))
}

fn play(q: &HashMap<&str, &str>, base: &str, ut: &str) -> Result<String, String> {
    let id = q.get("id").filter(|s| s.len() == 11).ok_or("id manquant")?;
    let caps = yt::Caps {
        codecs: q.get("c").unwrap_or(&"av01,vp9,avc1").split(',').map(str::to_owned).collect(),
        max_h: q.get("h").and_then(|s| s.parse().ok()).unwrap_or(2160),
        max_fps: q.get("fps").and_then(|s| s.parse().ok()).unwrap_or(60),
        hdr: q.get("hdr") == Some(&"1"),
        audio: q.get("ac").unwrap_or(&"opus,mp4a").split(',').map(str::to_owned).collect(),
        drc: q.get("drc") == Some(&"1"),
        atrack: q.get("at").map(|s| pct(s)).filter(|s| s.len() < 40).unwrap_or_default(),
    };
    let t = Instant::now();
    // adresses refusées par googlevideo (403 à répétition) : la TV en redemande de neuves, sans le cache
    let old_ip = if q.get("fresh") == Some(&"1") {
        println!("play {id} : adresses neuves demandées par la TV");
        yt::suspect();
        yt::forget(id).and_then(|p| p.fmts.first().and_then(|f| url_arg(&f.url, "ip").map(str::to_owned)))
    } else {
        None
    };
    let (mut p, mut cached) = yt::player(id)?;
    // adresses en cache trop proches de leur expiration (préchargées des heures plus tôt) : la vidéo entière ne
    // tiendrait pas (la TV les garde en plus de son côté) ; il faut au moins sa durée + 30 min (5 h au plus)
    let left = |p: &yt::Player| p.fmts.first().and_then(|f| url_arg(&f.url, "expire")).and_then(|e| e.parse::<i64>().ok()).map(|e| e - admin::unix() as i64);
    if cached && !p.live && left(&p).is_some_and(|l| l < (p.dur_ms as i64 / 1000 + 1800).min(5 * 3600)) {
        println!("play {id} : adresses du cache bientôt expirées ({} min), résolution neuve", left(&p).unwrap_or(0) / 60);
        yt::uncache(id);
        (p, cached) = yt::player(id)?;
    }
    // IP publique changée (box redémarrée) : toutes les adresses en cache sont mortes d'un coup
    if let (Some(o), Some(n)) = (old_ip, p.fmts.first().and_then(|f| url_arg(&f.url, "ip"))) {
        if o != n {
            println!("play {id} : IP publique changée ({o} → {n}), cache des adresses vidé");
            yt::forget_all();
        }
    }
    let (v, a) = yt::pick(&p, &caps);
    let (v, a) = (v.ok_or("aucune vidéo compatible")?, a.ok_or("aucune audio")?);
    // préchargement « À regarder plus tard » : formats choisis par les TV de ce compte, et adresses locales
    let acc = q.get("dev").and_then(|d| acct::account_of(d));
    if let Some(acc) = &acc {
        preload::note_caps(&acc.id, &caps);
    }
    // vidéo préchargée lisible par la TV : servie par ce serveur (réseau local)
    let pre = if p.live { None } else { preload::pick(id, &p, &caps) };
    let (v, a) = pre.unwrap_or((v, a));
    let pl = pre.and_then(|(v, a)| preload::local(id, v, a, base, ut));
    // clip musical : paroles synchronisées cherchées tout de suite (piste de sous-titres « Paroles »)
    if !p.live {
        lyrics::warm(id, &p.title, p.dur_ms);
    }
    let (vurl, aurl) = match &pl {
        Some((x, y)) => (x.as_str(), y.as_str()),
        None => (v.url.as_str(), a.url.as_str()),
    };
    if p.live {
        println!("play {id} : direct, segments de {} s, DVR {} ({} s)", p.seg, p.dvr, p.maxdvr);
    }
    println!(
        "play {id} dev={} : {}p{} {}{} + {} ({} ms{})",
        q.get("dev").unwrap_or(&"-"),
        v.h,
        v.fps,
        v.codec,
        if v.hdr { " HDR" } else { "" },
        if a.atrack.is_empty() { a.codec.clone() } else { format!("{} [{}]", a.codec, a.atrack) },
        t.elapsed().as_millis(),
        if pl.is_some() { ", préchargée" } else if cached { ", cache" } else { "" }
    );
    // « #L » (jamais envoyé à googlevideo) : direct en cours, la TV démarre au bord du direct
    let tag = if p.live { "#L" } else { "" };
    Ok(format!(
        "t {}\nd {}\nv {} {} {} {} {} {} {} {}{tag}\na {} {} {} {} {}{tag}\n",
        clean(&p.title),
        p.dur_ms,
        v.itag,
        v.mime,
        v.codec,
        v.w,
        v.h,
        v.fps,
        v.clen,
        vurl,
        a.itag,
        a.mime,
        a.codec,
        a.clen,
        aurl
    ) + &if p.live { format!("L {} {} {}\n", p.seg.max(1), p.dvr as u8, p.maxdvr) } else { String::new() }
        + &format!("g {:.2}
", a.loud)
        // validité restante des adresses (s) : la TV ne les réutilise pas au-delà (horloge murale, veille comprise)
        + &left(&p).map_or(String::new(), |l| format!("e {l}\n"))
        + &if v.hdr { format!("x {}
", v.tf) } else { String::new() }
        // pistes audio (doublages) : « A identifiant TAB nom TAB défaut », puis celle choisie
        + &yt::atracks(&p).iter().map(|t| format!("A {}\t{}\t{}\n", clean(&t.0), clean(&t.1), t.2 as u8)).collect::<String>()
        + &if a.atrack.is_empty() { String::new() } else { format!("k {}\n", a.atrack) }
        // piste son doublée automatiquement par YouTube (étiquette « Doublée automatiquement » des Shorts)
        + if a.url.contains("acont%3Ddubbed-auto") { "D 1\n" } else { "" }
        // qualités disponibles (⚙ → Qualité ne propose que celles-ci)
        + &format!("q {}
", yt::quals(&p, &caps).iter().map(|h| h.to_string()).collect::<Vec<_>>().join(",")))
}

fn subs(q: &HashMap<&str, &str>) -> Result<String, String> {
    let d = dev(q)?;
    let a = acct::account_of(d).ok_or("TV non connectée à un compte")?;
    let n: usize = q.get("n").and_then(|s| s.parse().ok()).unwrap_or(100);
    let t = Instant::now();
    let v = feed::get(&a)?;
    // le flux RSS ne dit pas ce qui a été regardé : part regardée d'après l'historique du compte
    let w = home::watched(&a);
    let mut o = String::with_capacity(n * 120);
    for x in v.iter().take(n) {
        // colonnes : …, 1 = Short, part regardée (%)
        crate::yt::warm_thumb(&x.id, x.short);
        o.push_str(&format!("f\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", x.id, x.ts, x.views, clean(&x.ch), clean(&x.title), x.short as u8, w.get(&x.id).copied().unwrap_or(0)));
    }
    println!("subs dev={d} « {} » : {} vidéos ({} ms)", a.name, v.len().min(n), t.elapsed().as_millis());
    Ok(o)
}

/// Accueil recommandé : "s TAB titre de rangée" puis "h TAB id TAB durée TAB direct(0/1) TAB chaîne TAB méta TAB titre".
fn home(q: &HashMap<&str, &str>) -> Result<String, String> {
    let d = dev(q)?;
    let a = acct::account_of(d).ok_or("TV non connectée à un compte")?;
    let t = Instant::now();
    let v = home::get(&a, q.get("fresh") == Some(&"1"))?;
    let mut o = String::with_capacity(32 << 10);
    for sh in v.iter() {
        o.push_str(&format!("s\t{}\n", clean(&sh.title)));
        for x in &sh.items {
            // à la fin : Short vertical (rangée « Shorts ») et couverture d'une playlist (anciennes TV : ignorés)
            crate::yt::warm_thumb(&x.id, x.short || x.badges.contains("REEL"));
            // carte de chaîne avec une nouvelle vidéo (pastille de la page Abonnements) : badge NEW
            let badges = if x.id.len() == 24 && x.id.starts_with("UC") && home::has_new(&a.id, &x.title) {
                if x.badges.is_empty() { "NEW".to_owned() } else { format!("{},NEW", x.badges) }
            } else {
                x.badges.clone()
            };
            o.push_str(&format!("h\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", x.id, clean(&x.dur), x.live as u8, clean(&x.ch), clean(&x.meta), clean(&x.title), x.pct, x.start, clean(&badges), x.short as u8, clean(&x.th)));
        }
        if !sh.more.is_empty() {
            o.push_str(&format!("S\t{}\n", sh.more));
        }
    }
    // aucune vidéo (compte neuf) : « n TAB titre TAB texte », message affiché à la place des rangées
    if v.is_empty() {
        if let Some((t, s)) = home::nudge(&a.id) {
            o.push_str(&format!("n\t{}\t{}\n", clean(&t), clean(&s)));
        }
    }
    println!("home dev={d} « {} » : {} rangées ({} ms)", a.name, v.len(), t.elapsed().as_millis());
    Ok(o)
}

/// Suggestions : "a id_suivante", puis rangées comme /v1/home.
fn next(q: &HashMap<&str, &str>) -> Result<String, String> {
    let a = acct_of(q)?;
    let (v, auto) = home::next(&a, vid(q)?)?;
    let mut o = String::with_capacity(16 << 10);
    if let Some(x) = auto {
        o.push_str(&format!("a {x}\n"));
    }
    for sh in &v {
        o.push_str(&format!("s\t{}\n", clean(&sh.title)));
        for x in &sh.items {
            crate::yt::warm_thumb(&x.id, x.short || x.badges.contains("REEL"));
            o.push_str(&format!("h\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", x.id, clean(&x.dur), x.live as u8, clean(&x.ch), clean(&x.meta), clean(&x.title), x.pct, x.start, clean(&x.badges)));
        }
    }
    Ok(o)
}

fn handle(mut s: TcpStream) {
    let _ = s.set_nodelay(true);
    // en-têtes et corps : 30 s au plus (connexions laissées ouvertes exprès depuis Internet)
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let mut line = String::new();
    let mut rd = BufReader::new(&s);
    if rd.read_line(&mut line).is_err() {
        return;
    }
    // lire tous les en-têtes : fermer avec des octets non lus provoque un RST qui écrase la réponse
    let (mut h, mut clen, mut host, mut tok, mut view, mut sess, mut tvh) = (String::new(), 0usize, String::new(), String::new(), String::new(), String::new(), String::new());
    // accès public (proxy HTTPS) : adresse du client, protocole d'origine, jeton de session
    let (mut fwd, mut proto, mut bearer) = (None::<String>, String::new(), String::new());
    // signature de l'appli (routes de connexion en accès public)
    let (mut apph, mut appsig) = (String::new(), String::new());
    // en-têtes bruts : relayés tels quels vers Ultimate Firefox Tube (/firefox/…)
    let ffw = line.split(' ').nth(1).is_some_and(|p| p == "/firefox" || p.starts_with("/firefox/"));
    let mut raw: Vec<String> = Vec::new();
    while rd.read_line(&mut h).is_ok_and(|n| n > 2) {
        if ffw && raw.len() < 100 {
            raw.push(h.clone());
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                clen = v.trim().parse().unwrap_or(0);
            } else if k.trim().eq_ignore_ascii_case("x-ut-token") {
                tok = v.trim().chars().take(64).collect();
            } else if k.trim().eq_ignore_ascii_case("x-ut-session") {
                sess = v.trim().chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect();
            } else if k.trim().eq_ignore_ascii_case("x-ut-view") {
                view = v.trim().chars().filter(|c| !c.is_control()).take(200).collect();
            } else if k.trim().eq_ignore_ascii_case("x-ut-tv") {
                // identité de la TV : « identifiant version nom » (droits d'administrateur, liste des TV)
                tvh = v.trim().chars().filter(|c| !c.is_control()).take(200).collect();
            } else if k.trim().eq_ignore_ascii_case("x-forwarded-for") || k.trim().eq_ignore_ascii_case("x-real-ip") || k.trim().eq_ignore_ascii_case("forwarded") {
                // première adresse de la chaîne : le client vu par le proxy
                let ip: String = v.split(',').next().unwrap_or("").trim().trim_start_matches("for=").trim_matches('"').chars().filter(|c| c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '[' | ']')).take(64).collect();
                if fwd.as_deref().is_none_or(str::is_empty) {
                    fwd = Some(ip);
                }
            } else if k.trim().eq_ignore_ascii_case("x-ut-app") {
                apph = v.trim().chars().take(128).collect();
            } else if k.trim().eq_ignore_ascii_case("x-ut-sig") {
                appsig = v.trim().chars().take(128).collect();
            } else if k.trim().eq_ignore_ascii_case("x-forwarded-proto") {
                proto = v.trim().chars().filter(|c| c.is_ascii_alphabetic()).take(8).collect::<String>().to_ascii_lowercase();
            } else if k.trim().eq_ignore_ascii_case("authorization") {
                bearer = v.trim().strip_prefix("Bearer ").unwrap_or("").trim().chars().filter(|c| c.is_ascii_hexdigit()).take(64).collect();
            } else if k.trim().eq_ignore_ascii_case("host") {
                host = v.trim().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '[' | ']')).take(100).collect();
            }
        }
        h.clear();
    }
    // navigateur de liaison (Ultimate Firefox Tube) servi à la même adresse : protégé par son jeton et son mot de
    // passe propres à chaque connexion (page noVNC et websocket relayés tels quels)
    if ffw {
        let rest = rd.buffer().to_vec();
        drop(rd);
        return link::ff_relay(s, &line, &raw, &rest);
    }
    // accès public : session obligatoire hors des routes ouvertes (voir auth.rs)
    let public = fwd.is_some() || admin::get("auth_all") == "1";
    let ip = fwd.clone().filter(|i| !i.is_empty()).unwrap_or_else(|| s.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default());
    // jeton aussi accepté dans l'adresse (« ut= ») : vidéos préchargées lues directement par le lecteur de la TV
    if bearer.is_empty() {
        let target = line.split(' ').nth(1).unwrap_or("");
        bearer = target.split(['?', '&']).find_map(|kv| kv.strip_prefix("ut=")).unwrap_or("").chars().filter(|c| c.is_ascii_hexdigit()).take(64).collect();
    }
    if public {
        let p = line.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("/").to_owned();
        // accès public : HTTPS obligatoire (le proxy indique le protocole d'origine)
        if fwd.is_some() && proto == "http" {
            let b = "e HTTPS obligatoire hors du réseau local\n";
            let _ = write!(s, "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
            return;
        }
        if auth::blocked(&ip) {
            let b = "e trop d'essais, patientez\n";
            let _ = write!(s, "HTTP/1.1 429 Too Many Requests\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
            return;
        }
        if p.starts_with("/v1/auth/") && !auth::app_ok(&apph, &appsig, line.split(' ').next().unwrap_or(""), &p) {
            auth::fail(&ip);
            let b = "e appli non reconnue\n";
            let _ = write!(s, "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
            return;
        }
        if !auth::open_path(&p) && !auth::check(&bearer) {
            // jeton de 256 bits, impossible à deviner : un jeton périmé (TV révoquée) ne bloque pas l'adresse
            let b = "e connexion requise (clé d'accès)\n";
            let _ = write!(s, "HTTP/1.1 401 Unauthorized\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
            return;
        }
    }
    // base des adresses données à la TV (vidéos préchargées) : https derrière le proxy, jeton de session ajouté
    let base = format!("{}://{host}", if public && proto != "http" { "https" } else { "http" });
    let ut = if public && !bearer.is_empty() { format!("&ut={bearer}") } else { String::new() };
    // vidéo préchargée (« À regarder plus tard ») servie à la TV, connexion gardée ouverte
    if line.starts_with("GET /v1/pl/") || line.starts_with("HEAD /v1/pl/") {
        preload::serve(&s, &mut rd, &line);
        return;
    }
    // corps : 32 Ko au plus, 1 Mo pour la page de liaison (fichier cookies.txt complet)
    let big = line.starts_with("POST /lier ") || line.starts_with("POST /link ") || line.starts_with("POST /v1/web/push ") || line.starts_with("POST /v1/tv/state");
    let _ = &ut;
    let mut body_in = vec![0u8; clen.min(if big { 1 << 20 } else { 32 << 10 })];
    if !body_in.is_empty() && std::io::Read::read_exact(&mut rd, &mut body_in).is_err() {
        return;
    }
    let body_in = String::from_utf8_lossy(&body_in).into_owned();
    let (path, q) = query(line.split(' ').nth(1).unwrap_or("/"));
    let tv: String = tvh.split(' ').next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect();
    if !tv.is_empty() {
        if let Some(d) = q.get("dev").copied().filter(|d| !d.is_empty() && d.len() <= 64 && d.bytes().all(|b| b.is_ascii_alphanumeric())) {
            admin::seen(&tvh, d);
        }
    }
    // DeArrow demandé par la TV : 1 titres, 2 miniatures
    let da: u8 = q.get("da").and_then(|v| v.parse().ok()).unwrap_or(0);
    // page de liaison de la session web (historique), ouverte depuis un ordinateur
    // télécommande web : chercher une vidéo et l'envoyer à une TV
    if path == "/tele" {
        let b = include_str!("remote_page.html");
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{b}", b.len());
        return;
    }
    if path == "/" || path == "/link" || path == "/lier" || path == "/lier/ff" || path == "/link/ff" {
        let (code, ctype, b) = if line.starts_with("POST ") {
            match if path == "/lier/ff" || path == "/link/ff" { link::ff_start(&body_in) } else { link::post(&body_in) } {
                Ok(b) => ("200 OK", "text/plain", b),
                Err(e) => ("400 Bad Request", "text/plain", format!("e {e}\n")),
            }
        } else {
            ("200 OK", "text/html", link::PAGE.to_owned())
        };
        let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: {ctype}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n{b}", b.len());
        return;
    }
    if path == "/v1/app/apk" {
        // dernière version publiée de l'appli TV (dist/ut.apk, poussée avec le dépôt)
        match std::fs::read("dist/ut.apk") {
            Ok(b) => {
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.android.package-archive\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len());
                let _ = s.write_all(&b);
                println!("mise à jour : APK envoyé ({} Ko) à {}", b.len() >> 10, q.get("dev").unwrap_or(&"une TV"));
            }
            Err(e) => {
                let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{e}", e.to_string().len());
            }
        }
        return;
    }
    if path == "/v1/thumb" || path == "/v1/avatar" || path == "/v1/img" {
        // binaire : JPEG (miniature 16:9 ou avatar de chaîne), gardé en cache côté serveur et côté TV
        let r = if path == "/v1/img" {
            let dim = |k: &str| q.get(k).and_then(|v| v.parse::<u32>().ok()).unwrap_or(176).clamp(32, 1280);
            api::img(&pct(q.get("u").copied().unwrap_or("")), dim("w"), dim("h")).map(std::sync::Arc::new)
        } else if path == "/v1/avatar" {
            let ch = q.get("ch").copied().unwrap_or("");
            acct_of(&q).and_then(|a| api::avatar(&a, ch)).map(std::sync::Arc::new)
        } else {
            q.get("id").filter(|s| s.len() == 11).ok_or_else(|| "id manquant".to_owned()).and_then(|id| {
                let w = q.get("w").and_then(|w| w.parse().ok()).unwrap_or(0);
                // largeur demandée par les TV : celle des miniatures préparées d'avance
                if w > 0 {
                    crate::yt::THUMB_W.store(w, std::sync::atomic::Ordering::Relaxed);
                }
                if q.get("s") == Some(&"1") {
                    yt::thumb_short(id)
                } else if let Some(b) = (da & 2 != 0).then(|| dearrow::thumb(id, w)).flatten() {
                    Ok(b)
                } else {
                    yt::thumb(id, w)
                }
            })
        };
        match r {
            Ok(b) => {
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nCache-Control: max-age=86400\r\nConnection: close\r\n\r\n", b.len());
                let _ = s.write_all(&b);
            }
            Err(e) => {
                let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{e}", e.len());
            }
        }
        return;
    }
    let r = match path {
        "/health" => Ok("ok".to_owned()),
        // notes de la dernière version publiée (description de sa release GitHub)
        "/v1/app/changelog" => Ok(changelog()),
        // identification : la TV (accueil, Paramètres › Serveur) vérifie qu'elle parle bien à ce serveur
        "/v1/hello" => Ok(format!("ultimate-agent-tube {}
", env!("CARGO_PKG_VERSION"))),
        "/v1/app/version" => std::fs::read_to_string("dist/version.txt").map_err(|_| "aucune version publiée".to_owned()),
        "/v1/play" => play(&q, &base, &ut),
        // accès public : défi à signer, puis connexion par clé (jeton de session)
        "/v1/auth/challenge" => Ok(auth::challenge()),
        "/v1/auth/login" => auth::login(&body_in, &ip),
        // TV hors du réseau local : demande d'accès (sa clé publique, « prénom@modèle »), puis son état
        "/v1/auth/request" => access::request(&body_in, &ip),
        "/v1/auth/status" => Ok(access::status(q.get("k").copied().unwrap_or(""), &ip)),
        // administration du serveur (droits : data/admins.txt, sur le serveur seulement)
        // Home Assistant : commandes pour les TV (clé ha_key), et changements de lecture des TV vers Home Assistant
        "/v1/ha" => ha::cmd(q.get("key").copied().unwrap_or(""), q.get("do").copied().unwrap_or(""), &pct(q.get("tv").copied().unwrap_or("all")), q.get("id").copied().unwrap_or("")),
        // intégration Home Assistant « Ultimate Smart Tube » : état de toutes les TV (attente longue), commande d'une TV
        "/v1/ha/tvs" => ha::key_ok(q.get("key").copied().unwrap_or("")).map(|_| cast::ha_tvs(q.get("v").and_then(|v| v.parse().ok()).unwrap_or(0))),
        "/v1/ha/cmd" => ha::key_ok(q.get("key").copied().unwrap_or("")).and_then(|_| cast::ha_cmd(q.get("tv").copied().unwrap_or(""), q.get("do").copied().unwrap_or(""), q.get("arg").copied().unwrap_or(""))),
        "/v1/ha/browse" => ha::key_ok(q.get("key").copied().unwrap_or("")).and_then(|_| cast::ha_browse(q.get("tv").copied().unwrap_or(""), q.get("what").copied().unwrap_or(""), &pct(q.get("q").copied().unwrap_or("")))),
        // anciennes versions de l'appli (webhook retiré)
        "/v1/ha/state" => Ok(String::new()),
        // nouvelles vidéos à annoncer sur la TV (réglage du serveur « notify ») : « n id TAB texte »
        "/v1/new" => acct_of(&q).and_then(|a| {
            let since: i64 = q.get("since").and_then(|s| s.parse().ok()).unwrap_or(0);
            match admin::get("notify").as_str() {
                "0" => Ok(String::new()),
                // toutes les chaînes : fil des abonnements (vidéos publiées depuis `since`, sans les Shorts)
                "all" => feed::get(&a).map(|v| v.iter().filter(|x| x.ts > since && !x.short).take(8).map(|x| format!("n {}\t{} a mis en ligne : {}\n", x.id, clean(&x.ch), clean(&x.title))).collect()),
                // chaînes avec la cloche : les notifications YouTube du compte (session web)
                _ => history::notifications(dev(&q)?).map(|v| v.iter().map(|(id, t)| format!("n {id}\t{}\n", clean(t))).collect()),
            }
        }),
        // réglages synchronisés entre les TV d'un compte, sauvegarde et restauration
        "/v1/prefs" => acct_of(&q).map(|a| prefs::get(&a.id)),
        "/v1/prefs/put" => acct_of(&q).and_then(|a| prefs::put(&a.id, &body_in)),
        "/v1/prefs/backup" => acct_of(&q).and_then(|a| prefs::backup(&a.id, &body_in)),
        "/v1/prefs/restore" => acct_of(&q).and_then(|a| prefs::restore(&a.id)),
        "/v1/admin" => dev(&q).and_then(|d| admin::page(&tvh, d)),
        "/v1/admin/set" => dev(&q).and_then(|d| admin::set_opt(&tvh, d, q.get("k").copied().unwrap_or(""), &pct(q.get("v").copied().unwrap_or("")))),
        "/v1/admin/do" => dev(&q).and_then(|d| admin::act(&tvh, d, q.get("a").copied().unwrap_or(""))),
        // clé secrète de la TV, donnée une seule fois (premier contact)
        "/v1/tvkey" => admin::tv_key(&tvh),
        // pilotage depuis le panneau d'administration : commandes attendues par la TV, état qu'elle envoie
        "/v1/tv/poll" => remote::poll(&tvh),
        "/v1/tv/state" => remote::state(&tvh, &body_in),
        "/v1/login/start" => dev(&q).and_then(acct::login_start).map(|(c, u, x)| format!("c {c}\nu {u}\nx {x}\n")),
        "/v1/login/status" => dev(&q).map(|d| format!("s {}\n", acct::login_status(d))),
        "/v1/logout" => dev(&q).map(|d| {
            acct::logout(d);
            "s none\n".to_owned()
        }),
        // « Regarder en tant qu'invité » : la TV (profil invité) passe sans compte Google
        "/v1/guest" => dev(&q).and_then(|d| {
            if admin::get("guest") == "0" {
                return Err("mode invité désactivé sur ce serveur".into());
            }
            acct::set_guest(d);
            Ok("s ok\n".to_owned())
        }),
        "/v1/me" => acct_of(&q).map(|a| {
            // @identifiant et e-mail : « Qui regarde ? », écrans du code de verrouillage
            let i = home::account_ids(&a).unwrap_or_default();
            format!("c {}\nn {}\nh {}\ne {}\n", a.id, clean(&a.name), clean(&i.handle.unwrap_or_default()), clean(&i.email.unwrap_or_default()))
        }),
        "/v1/subs" => subs(&q),
        "/v1/home" => home(&q),
        // suite d'une rangée de l'accueil (défilement vers la droite)
        "/v1/rowmore" => acct_of(&q).and_then(|a| home::row_more(&a, &pct(q.get("c").copied().filter(|c| !c.is_empty() && c.len() < 4000).ok_or("jeton manquant")?), q.get("f") == Some(&"p"))),
        "/v1/next" => next(&q),
        "/v1/cc" => vid(&q).and_then(|id| {
            // paroles synchronisées (LRCLIB) : piste de plus pour les clips musicaux
            let lyr = || yt::player(id).ok().and_then(|(p, _)| lyrics::find(id, &p.title, p.dur_ms));
            match q.get("i").and_then(|i| i.parse::<usize>().ok()) {
                Some(lyrics::LYRICS) => lyr().ok_or_else(|| "paroles introuvables".to_owned()),
                Some(i) => yt::cc_text(id, i),
                None => yt::cc_list(id).map(|s| s + &if lyr().is_some() { format!("t {}\tparoles\tParoles synchronisées\t0\n", lyrics::LYRICS) } else { String::new() }),
            }
        }),
        // chat d'un direct (lecture seule)
        "/v1/chat" => vid(&q).and_then(|id| {
            let c = pct(q.get("c").copied().unwrap_or(""));
            if c.len() > 2000 || c.contains(['\n', '\r', '\t']) { Err("jeton invalide".into()) } else { chat::get(id, &c) }
        }),
        "/v1/menu" => acct_of(&q).and_then(|a| home::menu(&a, vid(&q)?)),
        "/v1/menu_do" => acct_of(&q).and_then(|a| home::menu_do(&a, vid(&q)?, q.get("i").and_then(|i| i.parse().ok()).ok_or("i")?)),
        "/v1/playlists" => acct_of(&q).and_then(|a| home::playlists(&a, vid(&q)?)),
        "/v1/pl_set" => acct_of(&q).and_then(|a| home::playlist_set(&a, vid(&q)?, q.get("pl").copied().unwrap_or(""), q.get("on") == Some(&"1"))),
        // cast depuis le téléphone (protocole Lounge de YouTube)
        "/v1/cast/poll" => dev(&q).and_then(|d| cast::poll(d, &pct(q.get("name").copied().unwrap_or("")))),
        "/v1/cast/state" => dev(&q).and_then(|d| {
            let f = |k: &str| q.get(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            let v = q.get("v").copied().filter(|v| v.len() == 11).unwrap_or("");
            let vol = q.get("vol").and_then(|x| x.parse::<u32>().ok()).map(|x| x.min(100));
            let cc = q.get("cc").map(|c| if *c == "-" { "" } else { *c }).filter(|c| c.len() < 20 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'|'));
            let ql = q.get("q").and_then(|x| x.parse::<u32>().ok()).map(|x| (x, q.get("lp") == Some(&"1")));
            // pistes audio : jouée (at) et liste (ats, « id~nom~1|… ») ; enchaînement : vidéo (un) et délai (ut)
            let ats = pct(q.get("ats").copied().unwrap_or(""));
            let at = pct(q.get("at").copied().unwrap_or(""));
            let audio = q.get("at").map(|_| (at.as_str(), ats.as_str())).filter(|a| a.0.len() < 40 && a.1.len() < 2000 && !a.1.contains(['\t', '\n']));
            let up = q.get("un").copied().filter(|u| u.len() == 11 || u.is_empty()).map(|u| (u, q.get("ut").and_then(|x| x.parse::<u32>().ok()).unwrap_or(0)));
            cast::state(d, v, f("t"), f("d"), f("st") as i32, f("i") as i64, vol, cc, ql, audio, up)
        }),
        "/v1/cast/code" => dev(&q).and_then(|d| cast::code(d, &pct(q.get("name").copied().unwrap_or("")))),
        "/v1/cast/pair" => dev(&q).and_then(|d| cast::pair(d, q.get("code").copied().unwrap_or(""), &pct(q.get("name").copied().unwrap_or("")))),
        "/v1/cast/forget" => dev(&q).and_then(cast::forget),
        "/v1/cast/stop" => dev(&q).and_then(cast::stop),
        // historique YouTube : session web du compte dans le corps de la requête (jamais enregistrée ici)
        // cloche du bouton « Abonné » (Shorts) : état des notifications de la chaîne, puis changement
        "/v1/notif" => dev(&q).and_then(|d| {
            let id = match q.get("ch") {
                Some(_) => chan(&q)?,
                None => vid(&q)?,
            };
            history::notif_get(d, &body_in, id)
        }),
        "/v1/notif_set" => dev(&q).and_then(|d| {
            let p = pct(q.get("p").copied().unwrap_or(""));
            if p.is_empty() || p.len() > 600 || p.contains(['\n', '\r', '\t']) { Err("choix invalide".into()) } else { history::notif_set(d, &body_in, &p) }
        }),
        "/v1/history/check" => history::check(q.get("dev").copied().filter(|d| d.len() <= 64 && d.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or(""), &body_in),
        "/v1/history/ping" => dev(&q).and_then(|d| {
            let f = |k: &str| q.get(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            // s : début du morceau regardé quand il ne suit pas le précédent (après un saut)
            let s = q.get("s").and_then(|v| v.parse::<f64>().ok());
            // f=1 : la TV quitte la vidéo (envoi final du lecteur web)
            let v = vid(&q)?;
            match history::report(d, &body_in, v, f("t"), f("d"), q.get("p") == Some(&"1"), s, q.get("f") == Some(&"1")) {
                // session web refusée par YouTube pour la lecture : historique par le compte TV
                Err(e) if e.contains("UNPLAYABLE") => acct_of(&q).and_then(|a| home::history_tv(&a, d, v, f("t"), f("d"), s)),
                r => r,
            }
        }),
        "/v1/history/page" => dev(&q).and_then(|d| {
            let s = pct(q.get("q").copied().unwrap_or("")).trim().to_owned();
            let c = pct(q.get("c").copied().unwrap_or(""));
            if s.len() > 200 || c.len() > 4000 || c.contains(['\n', '\r', '\t']) { Err("paramètre invalide".into()) } else { history::page(d, &body_in, &s, &c, q.get("f").and_then(|f| f.parse().ok()).unwrap_or(0)) }
        }),
        "/v1/history/dbgplayer" => dev(&q).and_then(|d| history::dbg_player(d, &body_in, q.get("v").copied().unwrap_or(""))),
        // boutons de l'historique : état, suspendre, réactiver, tout effacer
        "/v1/history/ctl" => dev(&q).and_then(|d| history::ctl(d, &body_in, q.get("a").copied().unwrap_or(""))),
        // QR code d'une adresse (écran d'ajout de compte : google.com/device avec le code)
        "/v1/qr" => {
            let t = pct(q.get("t").copied().unwrap_or(""));
            if t.is_empty() || t.len() > 300 { Err("texte invalide".into()) } else { Ok(link::qr_line(&t)) }
        }
        // adresse de la page : celle par laquelle la TV joint le serveur quand elle passe par Internet
        "/v1/web/code" => dev(&q).and_then(|d| link::new_code(d, &host, if public { &base } else { "" }, &pct(q.get("tv").copied().unwrap_or("")))),
        "/v1/web/info" => link::info(q.get("c").copied().unwrap_or("")),
        "/v1/web/status" => Ok(link::status(q.get("c").copied().unwrap_or(""))),
        "/v1/web/forget" => dev(&q).and_then(history::forget),
        "/v1/web/ff" => Ok(link::ff_info()),
        "/v1/tele/tvs" => Ok(cast::tele_tvs()),
        "/v1/tele/send" => cast::tele_send(q.get("t").copied().unwrap_or(""), q.get("c").copied().unwrap_or(""), q.get("id").copied().unwrap_or("")),
        "/v1/tele/search" => cast::tele_dev(q.get("t").copied().unwrap_or("")).and_then(|d| acct::account_of(&d).ok_or_else(|| "TV sans compte".to_owned())).and_then(|a| {
            let s = pct(q.get("q").copied().unwrap_or("")).trim().to_owned();
            if s.is_empty() || s.len() > 200 { Err("recherche vide".into()) } else { home::search(&a, &s) }
        }),
        "/v1/web/push" => link::push(&tok, &view, &sess, &body_in),
        "/v1/web/ff/poll" => link::ff_poll(&tok, &view),
        "/v1/web/ff/cancel" => link::ff_cancel(q.get("t").copied().unwrap_or("")),
        "/v1/web/ff/yt" => link::ff_yt(&tok, &view, q.get("t").copied().unwrap_or("")),
        "/v1/web/ff/fail" => link::ff_fail(&tok, &view, q.get("t").copied().unwrap_or("")),
        "/v1/endscreen" => vid(&q).and_then(endscreen::get),
        // Signaler : motifs de YouTube (API officielle), puis signalement d'une vidéo
        "/v1/report/reasons" => acct_of(&q).and_then(|a| api::abuse_reasons(&a)),
        "/v1/report" => acct_of(&q).and_then(|a| {
            let ok = |s: &str| s.len() < 40 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || c == b'-');
            let r = q.get("r").copied().filter(|s| !s.is_empty() && ok(s)).ok_or("motif manquant")?;
            let s = q.get("s").copied().filter(|s| ok(s)).unwrap_or("");
            api::report(&a, vid(&q)?, r, s)
        }),
        // avis sur l'appli (⚙ → Commentaires) : gardés sur le serveur pour le développement
        "/v1/feedback" => dev(&q).and_then(|d| {
            let f = |k: &str| clean(&pct(q.get(k).copied().unwrap_or(""))).chars().take(300).collect::<String>();
            let line = format!("{} dev={d} vidéo={} version={} motif={} : {}\n", history::unix_now(), f("id"), f("v"), f("k"), f("t"));
            use std::io::Write as _;
            std::fs::OpenOptions::new().create(true).append(true).open("data/feedback.txt").and_then(|mut x| x.write_all(line.as_bytes())).map_err(|e| e.to_string())?;
            println!("avis : {}", line.trim_end());
            Ok("ok\n".into())
        }),
        "/v1/sb" => vid(&q).and_then(yt::storyboard),
        "/v1/skip" => vid(&q).and_then(sponsor::segments),
        // SponsorBlock : vidéos entièrement sponsorisées / en accès exclusif parmi les cartes affichées
        "/v1/sbfull" => Ok(sponsor::full_many(&q.get("ids").copied().unwrap_or("").split(',').filter(|i| i.len() == 11 && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).take(80).collect::<Vec<_>>())),
        "/v1/shorts" => acct_of(&q).and_then(|a| {
            let c = pct(q.get("c").copied().unwrap_or(""));
            if c.len() > 2000 || c.contains(['\n', '\r', '\t']) { Err("jeton invalide".into()) } else { home::shorts(&a, &c) }
        }),
        "/v1/browse" => acct_of(&q).and_then(|a| {
            // FE… (Bibliothèque), VL… (playlist), UC…~params~libellé (onglet d'une chaîne)
            let b = q
                .get("b")
                .copied()
                .filter(|b| {
                    ((b.starts_with("FE") || b.starts_with("VL")) && b.len() < 80 && b.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
                        || ((b.starts_with("UC") || b.starts_with("FE")) && b.contains('~') && b.len() < 300 && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-~%.".contains(&c)))
                })
                .ok_or("page inconnue")?;
            // mix ouvert depuis sa carte : « s » = vidéo de son image, mise en tête
            let seed = q.get("s").copied().filter(|s| s.len() == 11 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'));
            match q.get("c").map(|c| pct(c)).filter(|c| !c.is_empty() && c.len() < 4000 && !c.contains(['\n', '\r', '\t'])) {
                Some(c) => home::page_more(&a, b, &c),
                None => match seed {
                    Some(s) if b.starts_with("VLRD") => home::mix_page(&a, b, s),
                    _ => home::page(&a, b),
                },
            }
        }),
        "/v1/search" => acct_of(&q).and_then(|a| {
            let s = pct(q.get("q").copied().unwrap_or("")).trim().to_owned();
            if s.is_empty() || s.len() > 200 { Err("recherche vide".into()) } else { home::search_in(&a, &s, q.get("in").copied().unwrap_or("")) }
        }),
        "/v1/suggest" => {
            let s = pct(q.get("q").copied().unwrap_or("")).trim().to_owned();
            if s.is_empty() || s.len() > 200 { Ok(String::new()) } else { home::suggest(&s) }
        }
        "/v1/subspage" => acct_of(&q).and_then(|a| home::subs_page(&a)),
        "/v1/subtab" => acct_of(&q).and_then(|a| home::subs_tab(&a, q.get("c").copied().unwrap_or(""))),
        // YouTube complet (API officielle Data v3)
        "/v1/video" => acct_of(&q).and_then(|a| {
            let id = vid(&q)?;
            // Return YouTube Dislike demandé en parallèle de la fiche
            let rd = (q.get("ryd") == Some(&"1")).then(|| {
                let id = id.to_owned();
                thread::spawn(move || ryd::dislikes(&id))
            });
            // chapitres de YouTube (description validée ou automatiques), en parallèle eux aussi
            let ch = {
                let id = id.to_owned();
                thread::spawn(move || chapters::get(&id))
            };
            let mut s = api::video(&a, id)?;
            match ch.join() {
                Ok(c) if !c.is_empty() => s.push_str(&c),
                // pas de chapitres YouTube : ceux de la communauté SponsorBlock
                _ => s.push_str(&sponsor::chapters(id)),
            }
            if let Some(d) = rd.and_then(|h| h.join().ok().flatten()) {
                s.push_str(&format!("x {d}
"));
            }
            Ok(s)
        }),
        "/v1/replies" => q
            .get("id")
            .copied()
            .filter(|s| !s.is_empty() && s.len() < 80 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.'))
            .ok_or_else(|| "commentaire inconnu".to_owned())
            .and_then(|id| api::replies(id, q.get("page").copied().unwrap_or(""))),
        // publication d'un commentaire (texte dicté sur la TV), par la session web du compte
        "/v1/menu_undo" => acct_of(&q).and_then(|a| home::menu_undo(&a, vid(&q)?, q.get("i").and_then(|x| x.parse().ok()).unwrap_or(usize::MAX))),
        "/v1/comment_post" => dev(&q).and_then(|d| {
            let t = pct(q.get("t").copied().unwrap_or("")).replace(['\r'], "");
            if t.trim().is_empty() || t.len() > 9000 {
                Err("texte vide".into())
            } else {
                let r = history::comment_post(d, &body_in, vid(&q)?, t.trim());
                if let (Ok(s), Ok(a)) = (&r, acct_of(&q)) {
                    let cid = s.lines().find_map(|l| l.strip_prefix("i ")).unwrap_or("");
                    api::my_comment(&a, vid(&q)?, cid, t.trim());
                }
                r
            }
        }),
        // action sur un commentaire (J'aime, Je n'aime pas, réponse dictée), par la session web du compte
        "/v1/comment_act" => dev(&q).and_then(|d| {
            let c = q.get("c").copied().filter(|c| !c.is_empty() && c.len() < 80 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))).ok_or("commentaire manquant")?;
            let t = pct(q.get("t").copied().unwrap_or("")).replace('\r', "");
            history::comment_act(d, vid(&q)?, c, q.get("a").copied().unwrap_or(""), t.trim())
        }),
        // signaler un commentaire (session web) : motifs, puis envoi du motif choisi (confirmé sur la TV)
        "/v1/comment_report" => dev(&q).and_then(|d| {
            let c = q.get("c").copied().filter(|c| !c.is_empty() && c.len() < 80 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))).ok_or("commentaire manquant")?;
            match q.get("r").copied().filter(|r| !r.is_empty() && r.len() < 40 && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
                Some(r) => history::comment_report(d, vid(&q)?, c, r),
                None => history::comment_report_reasons(d, vid(&q)?, c),
            }
        }),
        "/v1/comments" => acct_of(&q).and_then(|a| api::comments(&a, q.get("dev").copied().unwrap_or(""), vid(&q)?, q.get("page").copied().unwrap_or(""))),
        "/v1/rate" => acct_of(&q).and_then(|a| api::rate(&a, vid(&q)?, q.get("r").copied().unwrap_or(""))),
        "/v1/sub" => acct_of(&q).and_then(|a| api::subscribe(&a, chan(&q)?, q.get("on") == Some(&"1"))),
        // page de chaîne de l'appli TV (InnerTube), sinon l'API officielle
        "/v1/channel" => acct_of(&q).and_then(|a| {
            let ch = chan(&q)?;
            home::channel(&a, ch).or_else(|e| {
                println!("chaîne {ch} : InnerTube : {e}");
                api::channel(&a, ch)
            })
        }),
        _ => Err("route inconnue".to_owned()),
    };
    if da & 1 != 0 && path == "/v1/home" {
        if let Ok(a) = acct_of(&q) {
            dearrow::want(&a.id);
        }
    }
    // fiche de la vidéo (lecteur) : titre DeArrow aussi
    let r = if da & 1 != 0 && path == "/v1/video" {
        r.map(|s| match vid(&q).ok().and_then(|id| dearrow::lookup(&[id], Duration::from_millis(900)).remove(id)).and_then(|b| b.title) {
            Some(t) => s.lines().map(|l| if l.starts_with("t ") { format!("t {t}") } else { l.to_owned() }).collect::<Vec<_>>().join("\n") + "\n",
            None => s,
        })
    } else {
        r
    };
    let r = if da & 1 != 0 && matches!(path, "/v1/home" | "/v1/next" | "/v1/subs" | "/v1/browse" | "/v1/history/page" | "/v1/search" | "/v1/subspage" | "/v1/subtab" | "/v1/channel") {
        r.map(dearrow::apply)
    } else {
        r
    };
    let (code, body) = match r {
        Ok(b) => ("200 OK", b),
        Err(e) => {
            println!("erreur {path}: {e}");
            // connexion refusée (clé révoquée…) : 403, pas 502 dont Cloudflare remplace le texte par sa propre page
            (if path.starts_with("/v1/auth/") { "403 Forbidden" } else { "502 Bad Gateway" }, format!("e {e}\n"))
        }
    };
    let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn main() {
    let port: u16 = std::env::var("SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(47820);
    let l = TcpListener::bind(("0.0.0.0", port)).unwrap_or_else(|e| panic!("bind port {port}: {e}"));
    println!("ut-agent {} ({})", env!("CARGO_PKG_VERSION"), env!("UT_RUSTC"));
    admin::init();
    ha::init();
    thread::spawn(yt::warm);
    thread::spawn(yt::mt_watch);
    thread::spawn(yt::mt_clean);
    thread::spawn(preload::background);
    thread::spawn(feed::background);
    thread::spawn(history::keeper);
    thread::spawn(dearrow::warm_loop);
    thread::spawn(access::serve_admin);
    thread::spawn(remote::watch);
    println!("pont Firefox : jeton {} (variable « Jeton du serveur » de l'egg Ultimate Firefox Tube)", link::token());
    println!("ut-agent prêt sur le port {port}");
    for s in l.incoming().flatten() {
        thread::spawn(move || handle(s));
    }
}
