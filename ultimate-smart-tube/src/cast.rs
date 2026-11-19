//! Cast depuis l'appli YouTube du téléphone.
//! - Découverte (DIAL) : réponses SSDP sur le réseau local + petit serveur HTTP (description de l'appareil,
//!   appli « YouTube ») ; le téléphone y envoie un code d'association, transmis au serveur.
//! - Commandes : le serveur tient la session Lounge avec YouTube ; on l'interroge en continu (/v1/cast/poll)
//!   et chaque ligne reçue part vers l'interface ; l'état de la lecture lui est renvoyé (/v1/cast/state).
use crate::net;
use crate::ui::{Ev, send};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::fd::FromRawFd;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering::Relaxed};
use std::time::Duration;

/// Cast activé (écoute des commandes) ; TV visible dans la liste de diffusion (DIAL).
static ON: AtomicBool = AtomicBool::new(false);
static DIAL: AtomicBool = AtomicBool::new(false);
static PORT: AtomicU16 = AtomicU16::new(0);
/// (serveur, compte de la TV, identifiant matériel de la TV)
static CFG: Mutex<(String, String, String)> = Mutex::new((String::new(), String::new(), String::new()));
/// dossier privé du compte (session web de l'historique)
static FILES: Mutex<String> = Mutex::new(String::new());
/// page « historique » ouverte (session web acceptée) jusqu'à cet instant
static LINK_UNTIL: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static STARTED: AtomicBool = AtomicBool::new(false);

pub const NAME: &str = "Ultimate Smart Tube";

pub fn set_cfg(srv: &str, dev: &str, dev0: &str, files: &str) {
    *CFG.lock().unwrap() = (srv.to_owned(), dev.to_owned(), dev0.to_owned());
    *FILES.lock().unwrap() = files.to_owned();
}

/// Ouvre la page de liaison de la session web pour 15 min ; adresse à saisir sur l'ordinateur.
pub fn open_link() -> Option<String> {
    *LINK_UNTIL.lock().unwrap() = Some(std::time::Instant::now() + Duration::from_secs(900));
    let srv: SocketAddr = CFG.lock().unwrap().0.parse().ok()?;
    let ip = local_ip(srv)?;
    let p = PORT.load(Relaxed);
    (p > 0).then(|| format!("http://{ip}:{p}/historique"))
}

/// Session web collée sur la page : fichier cookies.txt (Netscape) ou en-tête « Cookie: a=b; c=d ».
/// Renvoie l'en-tête normalisé, ou None.
fn norm_cookies(s: &str) -> Option<String> {
    let mut kv: Vec<String> = Vec::new();
    if s.lines().any(|l| l.split('\t').count() >= 7) {
        for l in s.lines().map(|l| l.strip_prefix("#HttpOnly_").unwrap_or(l)) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 7 && f[0].ends_with("youtube.com") && !f[5].is_empty() {
                kv.push(format!("{}={}", f[5].trim(), f[6].trim()));
            }
        }
    } else {
        let h = s.trim().trim_start_matches("Cookie:").trim_start_matches("cookie:").trim();
        kv = h.split(';').map(str::trim).filter(|x| x.contains('=')).map(str::to_owned).collect();
    }
    let h = kv.join("; ");
    (h.contains("SAPISID") && !h.contains(['\r', '\n'])).then_some(h)
}

/// Décodage d'un champ de formulaire (application/x-www-form-urlencoded).
fn form_dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => o.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    o.push(v);
                    i += 2;
                }
            }
            c => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

const PAGE: &str = r#"<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Ultimate Smart Tube - historique</title>
<style>body{font-family:system-ui,sans-serif;background:#0f0f0f;color:#f1f1f1;max-width:760px;margin:40px auto;padding:0 16px;line-height:1.5}textarea{width:100%;height:220px;background:#222;color:#f1f1f1;border:1px solid #444;border-radius:8px;padding:8px;font-family:monospace}button{background:#f1f1f1;color:#0f0f0f;border:0;border-radius:20px;padding:10px 24px;font-size:16px;font-weight:600;margin-top:12px;cursor:pointer}li{margin:6px 0}code{background:#222;padding:1px 5px;border-radius:4px}.n{color:#aaa;font-size:14px}</style></head><body>
<h1>Historique YouTube</h1>
<p>Pour que ce que vous regardez sur la TV apparaisse dans l'historique du compte, la TV a besoin de la session web de ce compte (ses cookies youtube.com). Elle reste dans le stockage privé de l'appli sur la TV et n'est jamais enregistrée sur le serveur.</p>
<ol>
<li>Ouvrez une <b>fenêtre de navigation privée</b>, allez sur <b>youtube.com</b> et connectez-vous avec le compte utilisé sur la TV.</li>
<li>Appuyez sur <b>F12</b> → onglet <b>Réseau</b>, rechargez la page, cliquez sur la première requête <code>www.youtube.com</code> et copiez la valeur de l'en-tête de requête <b>cookie</b>.<br><span class="n">Autre possibilité : un fichier cookies.txt de youtube.com (extension « Get cookies.txt LOCALLY »).</span></li>
<li>Collez-la ci-dessous (ou choisissez le fichier cookies.txt) et envoyez.</li>
<li><b>Fermez ensuite la fenêtre privée sans vous déconnecter</b> (se déconnecter invaliderait la session). La TV renouvelle ensuite la session d'elle-même : à faire une seule fois.</li>
</ol>
<p><input type="file" accept=".txt,text/plain" onchange="var f=this.files[0];if(f){var r=new FileReader();r.onload=function(){document.getElementById('c').value=r.result};r.readAsText(f)}"></p>
<form method="post" action="/historique"><textarea id="c" name="c" placeholder="Cookie : VISITOR_INFO1_LIVE=…; SAPISID=…; …" required></textarea><br><button type="submit">Envoyer à la TV</button></form>
</body></html>"#;

pub fn set_flags(on: bool, dial: bool) {
    let was = ON.swap(on, Relaxed);
    DIAL.store(on && dial, Relaxed);
    if was && !on {
        let (srv, dev, _) = CFG.lock().unwrap().clone();
        std::thread::spawn(move || {
            let _ = net::http(&srv, &format!("/v1/cast/stop?dev={dev}"));
        });
    }
}

pub fn enabled() -> bool {
    ON.load(Relaxed)
}

/// Fils du cast (une seule fois) : commandes, réponses SSDP, serveur DIAL.
pub fn start() {
    if STARTED.swap(true, Relaxed) {
        return;
    }
    std::thread::Builder::new().name("cast".into()).spawn(poll_loop).unwrap();
    std::thread::Builder::new().name("dial".into()).spawn(dial_http).unwrap();
    std::thread::Builder::new().name("ssdp".into()).spawn(ssdp).unwrap();
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn poll_loop() {
    loop {
        if !ON.load(Relaxed) {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        let (srv, dev, _) = CFG.lock().unwrap().clone();
        if dev.is_empty() {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        match net::http(&srv, &format!("/v1/cast/poll?dev={dev}&name={}", enc(NAME))) {
            Ok(b) => {
                for l in String::from_utf8_lossy(&b).lines().filter(|l| !l.is_empty()) {
                    crate::l!("cast : {}", l.split('\t').take(3).collect::<Vec<_>>().join(" "));
                    send(Ev::Cast(l.to_owned()));
                }
            }
            Err(_) => std::thread::sleep(Duration::from_secs(5)),
        }
    }
}

/// État de la lecture pour les téléphones : vidéo, position et durée (s), état (1 lecture, 2 pause,
/// 3 chargement, -1 rien), indice dans la liste.
pub fn state(v: &str, t: f64, d: f64, st: i32, i: usize) {
    let (srv, dev, _) = CFG.lock().unwrap().clone();
    let p = format!("/v1/cast/state?dev={dev}&v={v}&t={t:.2}&d={d:.2}&st={st}&i={i}");
    std::thread::spawn(move || {
        let _ = net::http(&srv, &p);
    });
}

/// Code d'association à saisir dans l'appli YouTube (« 123 456 789 012 »).
pub fn code() {
    let (srv, dev, _) = CFG.lock().unwrap().clone();
    std::thread::spawn(move || {
        let r = net::http(&srv, &format!("/v1/cast/code?dev={dev}&name={}", enc(NAME)));
        let c = r.ok().and_then(|b| String::from_utf8_lossy(&b).lines().find_map(|l| l.strip_prefix("c ").map(str::to_owned)));
        let c = c.map(|c| c.as_bytes().chunks(3).map(|x| String::from_utf8_lossy(x).into_owned()).collect::<Vec<_>>().join(" "));
        send(Ev::CastCode(c));
    });
}

pub fn forget() {
    let (srv, dev, _) = CFG.lock().unwrap().clone();
    std::thread::spawn(move || {
        let ok = net::http(&srv, &format!("/v1/cast/forget?dev={dev}")).is_ok();
        send(Ev::CastCode(if ok { Some("oublié".into()) } else { None }));
    });
}

fn uuid() -> String {
    let d = CFG.lock().unwrap().2.clone();
    let h: String = d.bytes().chain("ultimate-smart-tube".bytes()).map(|b| format!("{b:02x}")).collect::<String>().chars().chain(std::iter::repeat('0')).take(32).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

// ---------- découverte SSDP ----------

/// Socket UDP 1900 partagée (d'autres applis de la TV peuvent aussi écouter SSDP).
fn ssdp_socket() -> std::io::Result<UdpSocket> {
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0);
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let one: libc::c_int = 1;
        libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_REUSEADDR, &one as *const _ as *const libc::c_void, 4);
        libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_REUSEPORT, &one as *const _ as *const libc::c_void, 4);
        let mut a: libc::sockaddr_in = std::mem::zeroed();
        a.sin_family = libc::AF_INET as _;
        a.sin_port = 1900u16.to_be();
        if libc::bind(fd, &a as *const _ as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_in>() as _) < 0 {
            let e = std::io::Error::last_os_error();
            libc::close(fd);
            return Err(e);
        }
        Ok(UdpSocket::from_raw_fd(fd))
    }
}

/// Adresse locale utilisée pour joindre `to` (celle à annoncer au téléphone).
pub fn local_ip(to: SocketAddr) -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect(to).ok()?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) => Some(*a.ip()),
        _ => None,
    }
}

fn ssdp() {
    let s = loop {
        match ssdp_socket() {
            Ok(s) => break s,
            Err(e) => {
                crate::l!("cast : SSDP indisponible ({e}), nouvel essai dans 30 s");
                std::thread::sleep(Duration::from_secs(30));
            }
        }
    };
    if let Err(e) = s.join_multicast_v4(&Ipv4Addr::new(239, 255, 255, 250), &Ipv4Addr::UNSPECIFIED) {
        crate::l!("cast : SSDP multicast : {e}");
    }
    crate::l!("cast : SSDP prêt");
    let mut b = [0u8; 2048];
    loop {
        let Ok((n, from)) = s.recv_from(&mut b) else { continue };
        if !DIAL.load(Relaxed) || PORT.load(Relaxed) == 0 {
            continue;
        }
        let m = String::from_utf8_lossy(&b[..n]);
        if !m.starts_with("M-SEARCH") {
            continue;
        }
        let st = m.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("ST")).map(|(_, v)| v.trim().to_owned())).unwrap_or_default();
        let id = uuid();
        if !["urn:dial-multiscreen-org:service:dial:1", "urn:dial-multiscreen-org:device:dial:1", "upnp:rootdevice", "ssdp:all"].contains(&st.as_str()) && st != format!("uuid:{id}") {
            continue;
        }
        let Some(ip) = local_ip(from) else { continue };
        let r = format!(
            "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nEXT:\r\nLOCATION: http://{ip}:{}/dd.xml\r\nSERVER: Linux/4.9 UPnP/1.1 UltimateSmartTube/1.0\r\nST: {st}\r\nUSN: uuid:{id}::{st}\r\nBOOTID.UPNP.ORG: 1\r\nCONFIGID.UPNP.ORG: 1\r\n\r\n",
            PORT.load(Relaxed)
        );
        let _ = s.send_to(r.as_bytes(), from);
    }
}

// ---------- serveur DIAL ----------

fn dial_http() {
    let l = (56790..56800).find_map(|p| TcpListener::bind(("0.0.0.0", p)).ok());
    let Some(l) = l else {
        crate::l!("cast : aucun port libre pour DIAL");
        return;
    };
    PORT.store(l.local_addr().map(|a| a.port()).unwrap_or(0), Relaxed);
    crate::l!("cast : DIAL sur le port {}", PORT.load(Relaxed));
    for c in l.incoming().flatten() {
        std::thread::spawn(move || dial_conn(c));
    }
}

fn dial_conn(mut c: TcpStream) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
    let ip = match c.local_addr() {
        Ok(SocketAddr::V4(a)) => *a.ip(),
        _ => return,
    };
    let port = PORT.load(Relaxed);
    let mut rd = BufReader::new(match c.try_clone() {
        Ok(x) => x,
        Err(_) => return,
    });
    let mut line = String::new();
    if rd.read_line(&mut line).is_err() {
        return;
    }
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if rd.read_line(&mut h).unwrap_or(0) <= 2 {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0).min(64 << 10);
            }
        }
    }
    let mut body = vec![0u8; len];
    if len > 0 && rd.read_exact(&mut body).is_err() {
        return;
    }
    let mut w = line.split_whitespace();
    let (m, path) = (w.next().unwrap_or(""), w.next().unwrap_or("/"));
    let base = format!("http://{ip}:{port}");
    let reply = |c: &mut TcpStream, code: &str, extra: &str, ctype: &str, b: &str| {
        let _ = write!(c, "HTTP/1.1 {code}\r\n{extra}Content-Type: {ctype}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n{b}", b.len());
    };
    // page de liaison de la session web (historique), ouverte depuis les Paramètres
    if path == "/historique" {
        let open = LINK_UNTIL.lock().unwrap().is_some_and(|t| std::time::Instant::now() < t);
        if !open {
            reply(&mut c, "403 Forbidden", "", "text/html; charset=utf-8", "<p>Page fermée : sur la TV, Paramètres → Historique YouTube → Lier la session web.</p>");
            return;
        }
        if m == "POST" {
            let b = String::from_utf8_lossy(&body);
            let raw = b.split('&').find_map(|kv| kv.strip_prefix("c=")).map(form_dec).unwrap_or_default();
            match norm_cookies(&raw) {
                Some(h) => {
                    let f = FILES.lock().unwrap().clone();
                    let _ = std::fs::write(format!("{f}/cookies.txt"), &h);
                    *LINK_UNTIL.lock().unwrap() = None;
                    crate::l!("historique : session web reçue ({} cookies)", h.matches('=').count());
                    send(Ev::WebSession(h));
                    reply(&mut c, "200 OK", "", "text/html; charset=utf-8", "<!doctype html><meta charset=utf-8><body style='font-family:sans-serif;background:#0f0f0f;color:#f1f1f1;padding:40px'><h1>Session reçue</h1><p>La TV la vérifie auprès de YouTube : regardez l'écran de la TV. Vous pouvez fermer la fenêtre privée (sans vous déconnecter).</p>");
                }
                None => reply(&mut c, "400 Bad Request", "", "text/html; charset=utf-8", "<!doctype html><meta charset=utf-8><body style='font-family:sans-serif;padding:40px'><p>Session introuvable : il faut les cookies de youtube.com d'un compte connecté (avec SAPISID). <a href='/historique'>Recommencer</a></p>"),
            }
        } else {
            reply(&mut c, "200 OK", "", "text/html; charset=utf-8", PAGE);
        }
        return;
    }
    if !DIAL.load(Relaxed) {
        reply(&mut c, "404 Not Found", "", "text/plain", "");
        return;
    }
    match (m, path) {
        ("GET", "/dd.xml") => {
            let x = format!(
                "<?xml version=\"1.0\"?>\n<root xmlns=\"urn:schemas-upnp-org:device-1-0\"><specVersion><major>1</major><minor>0</minor></specVersion><URLBase>{base}</URLBase><device><deviceType>urn:dial-multiscreen-org:device:dial:1</deviceType><friendlyName>{NAME}</friendlyName><manufacturer>Ultimate Smart Tube</manufacturer><modelName>Android TV</modelName><UDN>uuid:{}</UDN><serviceList><service><serviceType>urn:dial-multiscreen-org:service:dial:1</serviceType><serviceId>urn:dial-multiscreen-org:serviceId:dial</serviceId><controlURL>/ssdp/notfound</controlURL><eventSubURL>/ssdp/notfound</eventSubURL><SCPDURL>/ssdp/notfound</SCPDURL></service></serviceList></device></root>",
                uuid()
            );
            reply(&mut c, "200 OK", &format!("Application-URL: {base}/apps\r\n"), "application/xml", &x);
        }
        ("GET", "/apps/YouTube") => {
            let x = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<service xmlns=\"urn:dial-multiscreen-org:schemas:dial\" dialVer=\"1.7\"><name>YouTube</name><options allowStop=\"true\"/><state>running</state><link rel=\"run\" href=\"run\"/></service>";
            reply(&mut c, "200 OK", "", "application/xml", x);
        }
        ("POST", "/apps/YouTube") => {
            // lancement depuis le téléphone : « pairingCode=…&theme=cl&… »
            let b = String::from_utf8_lossy(&body);
            let code = b.split('&').find_map(|kv| kv.strip_prefix("pairingCode=")).unwrap_or("").to_owned();
            crate::l!("cast : lancement DIAL ({})", if code.is_empty() { "sans code" } else { "code reçu" });
            if !code.is_empty() {
                let (srv, dev, _) = CFG.lock().unwrap().clone();
                std::thread::spawn(move || {
                    let _ = net::http(&srv, &format!("/v1/cast/pair?dev={dev}&code={}&name={}", enc(&code), enc(NAME)));
                });
            }
            reply(&mut c, "201 Created", &format!("Location: {base}/apps/YouTube/run\r\n"), "text/plain", "");
        }
        ("DELETE", p) if p.starts_with("/apps/YouTube") => reply(&mut c, "200 OK", "", "text/plain", ""),
        _ => reply(&mut c, "404 Not Found", "", "text/plain", ""),
    }
}
