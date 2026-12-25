use rustls::{ClientConfig, ClientConnection, StreamOwned, pki_types::ServerName};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::os::fd::AsRawFd;
use std::sync::{Arc, OnceLock};

static CFG: OnceLock<Arc<ClientConfig>> = OnceLock::new();

/// DNS de la TV pour les serveurs vidéo : 0 système (opérateur), 1 Google, 2 Cloudflare, 3 Google chiffré,
/// 4 Cloudflare chiffré (DNS sur TLS, port 853).
/// Toujours en IPv4 : les adresses googlevideo sont liées à l'IPv4 publique du serveur.
static DNS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static DCACHE: std::sync::Mutex<Option<std::collections::HashMap<String, (Ipv4Addr, std::time::Instant)>>> = std::sync::Mutex::new(None);

/// Identifiant de la TV (celui du profil d'origine), envoyé au serveur dans l'en-tête X-UT-TV avec la version et
/// le nom de la TV : droits d'administrateur du serveur, liste des TV.
static TVID: OnceLock<String> = OnceLock::new();

pub fn set_tv(id: &str) {
    let _ = TVID.set(id.to_owned());
}

/// Nom de code de la TV (6 premiers caractères de son identifiant), à donner dans data/admins.txt du serveur.
pub fn tv_code() -> String {
    TVID.get().map(|t| t.chars().take(6).collect::<String>().to_ascii_lowercase()).unwrap_or_default()
}

/// Clé secrète de la TV, donnée par le serveur au premier contact (droits d'administrateur).
static TVKEY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Clé de la TV : lue dans ses fichiers, sinon demandée au serveur (une seule fois) et gardée.
pub fn ensure_key(base: &str, srv: &str) {
    if !TVKEY.lock().unwrap().is_empty() {
        return;
    }
    let f = format!("{base}/tvkey.txt");
    let k = std::fs::read_to_string(&f).ok().map(|s| s.trim().to_owned()).filter(|s| s.len() >= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric()));
    let k = match k {
        Some(k) => k,
        None => match http(srv, "/v1/tvkey") {
            Ok(b) => {
                let Some(k) = String::from_utf8_lossy(&b).lines().find_map(|l| l.strip_prefix("k ")).map(|k| k.trim().to_owned()) else { return };
                let _ = std::fs::write(&f, &k);
                crate::l!("clé de la TV reçue du serveur");
                k
            }
            Err(e) => {
                crate::l!("clé de la TV : {e}");
                return;
            }
        },
    };
    *TVKEY.lock().unwrap() = k;
}

fn tv_hdr() -> String {
    let Some(id) = TVID.get() else { return String::new() };
    let name: String = crate::tv_name()
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    let name = if name.is_empty() { "-".to_owned() } else { name };
    format!("X-UT-TV: {id} {} {name} {}\r\n", option_env!("UT_VN").unwrap_or(env!("CARGO_PKG_VERSION")), TVKEY.lock().unwrap())
}

/// DeArrow demandé au serveur (1 titres, 2 miniatures), ajouté à chaque requête.
static DA: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_da(v: u8) {
    DA.store(v, std::sync::atomic::Ordering::Relaxed);
}

pub fn set_dns(m: &str) {
    let v = match m {
        "google" => 1,
        "cf" => 2,
        "google_tls" => 3,
        "cf_tls" => 4,
        _ => 0,
    };
    if DNS.swap(v, std::sync::atomic::Ordering::Relaxed) != v {
        DCACHE.lock().unwrap().take();
    }
}

/// Adresse IPv4 de `host` (port 443) : DNS choisi (requête UDP directe, mise en cache selon sa durée de vie),
/// repli sur le DNS du système en cas d'échec.
fn addr4(host: &str) -> io::Result<SocketAddr> {
    let m = DNS.load(std::sync::atomic::Ordering::Relaxed);
    if m > 0 {
        // résolutions simultanées du même nom (vidéo et son en parallèle) : une seule requête, les autres
        // attendent son résultat (mis en cache) au lieu d'interroger le DNS chacune de leur côté
        let lk = {
            static LOCKS: std::sync::Mutex<Option<std::collections::HashMap<String, Arc<std::sync::Mutex<()>>>>> = std::sync::Mutex::new(None);
            let mut g = LOCKS.lock().unwrap();
            let m = g.get_or_insert_default();
            if m.len() > 200 {
                m.retain(|_, l| Arc::strong_count(l) > 1);
            }
            m.entry(host.to_owned()).or_default().clone()
        };
        let _one = lk.lock().unwrap();
        let now = std::time::Instant::now();
        if let Some((ip, exp)) = DCACHE.lock().unwrap().get_or_insert_default().get(host).copied() {
            if exp > now {
                return Ok(SocketAddr::from((ip, 443)));
            }
        }
        let srvs: [[u8; 4]; 2] = if m & 1 == 1 { [[8, 8, 8, 8], [8, 8, 4, 4]] } else { [[1, 1, 1, 1], [1, 0, 0, 1]] };
        for s in srvs {
            let r = if m >= 3 { query_tls(host, s) } else { query_a(host, SocketAddr::from((s, 53))) };
            match r {
                Ok((ip, ttl)) => {
                    crate::l!("DNS {}.{}.{}.{} : {host} → {ip} en {} ms", s[0], s[1], s[2], s[3], now.elapsed().as_millis());
                    let mut g = DCACHE.lock().unwrap();
                    let c = g.get_or_insert_default();
                    if c.len() > 500 {
                        c.clear();
                    }
                    c.insert(host.to_owned(), (ip, now + std::time::Duration::from_secs(ttl.clamp(30, 3600))));
                    return Ok(SocketAddr::from((ip, 443)));
                }
                Err(e) => crate::l!("DNS {}.{}.{}.{} : {host} : {e}", s[0], s[1], s[2], s[3]),
            }
        }
        crate::l!("DNS : repli sur le DNS du système pour {host}");
    }
    (host, 443).to_socket_addrs()?.find(|a| a.is_ipv4()).ok_or_else(|| io::Error::other("no ipv4"))
}

/// Question DNS de type A pour `host`.
fn dns_q(host: &str) -> io::Result<Vec<u8>> {
    let id = (crate::now_ns() >> 10) as u16;
    let mut q = vec![(id >> 8) as u8, id as u8, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for l in host.trim_end_matches('.').split('.') {
        if l.is_empty() || l.len() > 63 {
            return Err(io::Error::other("nom invalide"));
        }
        q.push(l.len() as u8);
        q.extend_from_slice(l.as_bytes());
    }
    q.extend_from_slice(&[0, 0, 1, 0, 1]);
    Ok(q)
}

/// Requête DNS de type A (UDP, 400 ms au plus) : (adresse, durée de vie en s).
fn query_a(host: &str, srv: impl Into<SocketAddr>) -> io::Result<(Ipv4Addr, u64)> {
    let s = UdpSocket::bind("0.0.0.0:0")?;
    s.set_read_timeout(Some(std::time::Duration::from_millis(400)))?;
    let q = dns_q(host)?;
    s.send_to(&q, srv.into())?;
    let mut buf = [0u8; 1500];
    loop {
        let (n, _) = s.recv_from(&mut buf)?;
        if n < q.len() || buf[..2] != q[..2] {
            continue;
        }
        return dns_a(&q, &buf[..n]);
    }
}

/// DNS chiffré (DNS sur TLS, RFC 7858) : une connexion TLS par serveur gardée ouverte et réutilisée (la poignée de
/// main TLS ne se paie qu'une fois), refaite si le serveur l'a fermée. 400 ms au plus par réponse.
fn query_tls(host: &str, s: [u8; 4]) -> io::Result<(Ipv4Addr, u64)> {
    type Dot = StreamOwned<ClientConnection, TcpStream>;
    static DOT: std::sync::Mutex<Option<([u8; 4], Box<Dot>)>> = std::sync::Mutex::new(None);
    let q = dns_q(host)?;
    let mut m = vec![(q.len() >> 8) as u8, q.len() as u8];
    m.extend_from_slice(&q);
    let mut g = DOT.lock().unwrap();
    for fresh in [false, true] {
        if fresh || g.as_ref().is_none_or(|(a, _)| *a != s) {
            let t = TcpStream::connect_timeout(&SocketAddr::from((s, 853)), std::time::Duration::from_millis(800))?;
            t.set_nodelay(true)?;
            t.set_read_timeout(Some(std::time::Duration::from_millis(400)))?;
            static DCFG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
            let c = DCFG.get_or_init(|| {
                let mut c = (*cfg()).clone();
                c.alpn_protocols = vec![b"dot".to_vec()];
                Arc::new(c)
            });
            let sn = ServerName::try_from(if s[0] == 8 { "dns.google" } else { "one.one.one.one" }).map_err(io::Error::other)?;
            *g = Some((s, Box::new(StreamOwned::new(ClientConnection::new(c.clone(), sn).map_err(io::Error::other)?, t))));
        }
        let st = &mut g.as_mut().unwrap().1;
        let r = (|| {
            st.write_all(&m)?;
            st.flush()?;
            let mut l = [0u8; 2];
            st.read_exact(&mut l)?;
            let mut b = vec![0u8; u16::from_be_bytes(l) as usize];
            st.read_exact(&mut b)?;
            Ok::<_, io::Error>(b)
        })();
        match r {
            Ok(b) if b.len() >= q.len() && b[..2] == q[..2] => return dns_a(&q, &b),
            // connexion fermée par le serveur (inactivité) : une nouvelle, une seule fois
            Err(_) | Ok(_) if !fresh => *g = None,
            Ok(_) => return Err(io::Error::other("réponse DNS invalide")),
            Err(e) => {
                *g = None;
                return Err(e);
            }
        }
    }
    Err(io::Error::other("DNS chiffré injoignable"))
}

/// Adresse IPv4 (et durée de vie) de la réponse `b` à la question `q`.
fn dns_a(q: &[u8], b: &[u8]) -> io::Result<(Ipv4Addr, u64)> {
    let n = b.len();
    {
        if b[3] & 0xf != 0 {
            return Err(io::Error::other(format!("code {}", b[3] & 0xf)));
        }
        let an = u16::from_be_bytes([b[6], b[7]]);
        // la question revient à l'identique : les réponses suivent
        let mut p = q.len();
        for _ in 0..an {
            loop {
                let l = *b.get(p).ok_or_else(|| io::Error::other("réponse tronquée"))? as usize;
                if l == 0 {
                    p += 1;
                    break;
                }
                if l & 0xc0 == 0xc0 {
                    p += 2;
                    break;
                }
                p += 1 + l;
            }
            if p + 10 > n {
                break;
            }
            let t = u16::from_be_bytes([b[p], b[p + 1]]);
            let ttl = u32::from_be_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]) as u64;
            let rl = u16::from_be_bytes([b[p + 8], b[p + 9]]) as usize;
            p += 10;
            if t == 1 && rl == 4 && p + 4 <= n {
                return Ok((Ipv4Addr::new(b[p], b[p + 1], b[p + 2], b[p + 3]), ttl));
            }
            p += rl;
        }
        return Err(io::Error::other("pas d'adresse IPv4"));
    }
}

pub fn cfg() -> Arc<ClientConfig> {
    CFG.get_or_init(|| {
        let mut r = rustls::RootCertStore::empty();
        r.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        // ChaCha20 en tête : sur ARMv7 (32 bits) ring n'a pas d'AES matériel, ChaCha20-NEON est bien plus rapide
        let mut pr = rustls::crypto::ring::default_provider();
        pr.cipher_suites.sort_by_key(|c| !matches!(c.suite(), rustls::CipherSuite::TLS13_CHACHA20_POLY1305_SHA256 | rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256 | rustls::CipherSuite::TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256));
        let mut c = ClientConfig::builder_with_provider(Arc::new(pr))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(r)
            .with_no_client_auth();
        c.alpn_protocols = vec![b"http/1.1".to_vec()];
        Arc::new(c)
    })
    .clone()
}

/// "https://host/path?q" -> (host, "/path?q")
pub fn split(url: &str) -> (String, String) {
    let u = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
    let i = u.find('/').unwrap_or(u.len());
    (u[..i].to_owned(), if i < u.len() { u[i..].to_owned() } else { "/".to_owned() })
}

pub fn param<'a>(url: &'a str, k: &str) -> Option<&'a str> {
    let q = &url[url.find('?')? + 1..];
    q.split('&').find_map(|kv| kv.strip_prefix(k).and_then(|r| r.strip_prefix('=')))
}

/// Connexions TLS ouvertes d'avance (préchargement, lecture en cours) et réutilisées au clic ou à une avance /
/// recul : (connexion, mise en réserve). Plus de 12 s sans servir, elle a pu être fermée par YouTube : écartée.
static POOL: std::sync::Mutex<Vec<(Conn, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
const POOL_AGE: std::time::Duration = std::time::Duration::from_secs(12);

pub fn pool_take(host: &str) -> Option<Conn> {
    let mut g = POOL.lock().unwrap();
    g.retain(|x| x.1.elapsed() < POOL_AGE);
    // la plus récente d'abord (la plus sûrement encore ouverte)
    let i = g.iter().rposition(|c| c.0.host == host)?;
    Some(g.remove(i).0)
}

pub fn pool_put(c: Conn) {
    let mut g = POOL.lock().unwrap();
    g.retain(|x| x.1.elapsed() < POOL_AGE);
    if g.len() >= 6 {
        g.remove(0);
    }
    g.push((c, std::time::Instant::now()));
}

/// Connexions en réserve vers `host` encore fraîches dans `margin` (elles le seront au moins jusque-là).
pub fn pool_fresh(host: &str, margin: std::time::Duration) -> usize {
    POOL.lock().unwrap().iter().filter(|x| x.0.host == host && x.1.elapsed() + margin < POOL_AGE).count()
}

/// Résultat d'une résolution : URL des flux + codec et taille de la vidéo (pour préparer le décodeur).
#[derive(Clone, Default)]
pub struct Res {
    pub dur: i64,
    pub v: String,
    pub a: String,
    pub mime: String,
    pub w: i32,
    pub h: i32,
    /// HDR : 0 non, 1 PQ (HDR10), 2 HLG
    pub color: i32,
    /// direct : durée d'un segment (ms), fenêtre de retour en arrière (ms, 0 = pas de DVR)
    pub seg: i64,
    pub dvr: i64,
    /// écart de volume avec la cible de YouTube (dB, positif = trop fort)
    pub loud: f32,
    /// codecs complets (« av01.0.08M.08 », « opus »), images/s, taille du flux vidéo (octets)
    pub vcodec: String,
    pub acodec: String,
    pub fps: i32,
    pub vclen: u64,
    /// qualités disponibles (petit côté, de la meilleure à la moins bonne)
    pub quals: Vec<i32>,
    /// pistes audio (doublages) : (identifiant, nom, par défaut) ; piste choisie (vide : par défaut)
    pub tracks: Vec<(String, String, bool)>,
    pub atrack: String,
    /// piste son doublée automatiquement par YouTube
    pub adub: bool,
    /// expiration des adresses (heure murale, s depuis 1970 ; 0 inconnue)
    pub exp: i64,
}

pub fn unix_s() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Res {
    /// Adresses encore valables pour toute la vidéo (sa durée + 10 min, 5 h au plus). Comptée à l'heure murale :
    /// l'horloge d'Instant s'arrête quand la TV est en veille (vidéo résolue à 4 h, lancée à 18 h : adresses mortes).
    pub fn valid_for_play(&self) -> Option<bool> {
        (self.exp > 0).then(|| self.exp - unix_s() > (self.dur / 1000 + 600).min(5 * 3600))
    }
}

pub struct Resp {
    pub status: u16,
    pub len: Option<u64>,
    pub loc: Option<String>,
    /// direct : numéro du dernier segment disponible (X-Head-Seqnum) et son heure média (X-Head-Time-Millis)
    pub head: Option<u64>,
    pub head_ms: Option<i64>,
    /// corps en « chunked » (segment de direct envoyé au fil de sa production)
    pub chunked: bool,
}

/// Flux d'une connexion : TLS (googlevideo) ou en clair (vidéo préchargée servie par le serveur du réseau local).
enum St {
    T(Box<StreamOwned<ClientConnection, TcpStream>>),
    P(TcpStream),
}

impl Read for St {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self {
            St::T(s) => s.read(b),
            St::P(s) => s.read(b),
        }
    }
}

impl Write for St {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self {
            St::T(s) => s.write(b),
            St::P(s) => s.write(b),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            St::T(s) => s.flush(),
            St::P(s) => s.flush(),
        }
    }
}

pub struct Conn {
    s: St,
    pub host: String,
    rb: Box<[u8]>,
    rp: usize,
    rl: usize,
    /// nombre de délais de 300 ms tolérés en attendant les en-têtes (20 = 6 s ; plus long au bord d'un direct)
    pub wait: u32,
}

impl Conn {
    pub fn open(host: &str) -> io::Result<Self> {
        // « hôte:port » : le serveur du réseau local (vidéo préchargée), en clair
        let plain = host.contains(':');
        let t = if plain {
            connect_srv(&srv_real(host))?
        } else {
            // IPv4 forcé : les URL googlevideo sont liées à l'IP (cf. NAT IPv4 partagé avec le serveur)
            TcpStream::connect(addr4(host)?)?
        };
        t.set_nodelay(true)?;
        t.set_read_timeout(Some(std::time::Duration::from_millis(300)))?;
        unsafe {
            let v: libc::c_int = 4 << 20;
            libc::setsockopt(t.as_raw_fd(), libc::SOL_SOCKET, libc::SO_RCVBUF, &v as *const _ as *const libc::c_void, 4);
        }
        let s = if plain {
            St::P(t)
        } else {
            let sn = ServerName::try_from(host.to_owned()).map_err(io::Error::other)?;
            let c = ClientConnection::new(cfg(), sn).map_err(io::Error::other)?;
            St::T(Box::new(StreamOwned::new(c, t)))
        };
        Ok(Self { s, host: host.to_owned(), rb: vec![0; 1 << 16].into_boxed_slice(), rp: 0, rl: 0, wait: 20 })
    }

    pub fn get(&mut self, path: &str) -> io::Result<Resp> {
        self.req("GET", path)
    }

    /// Requête HTTP/1.1 ; pour HEAD, aucun corps ne suit les en-têtes.
    pub fn req(&mut self, m: &str, path: &str) -> io::Result<Resp> {
        let req = format!(
            "{m} {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Mozilla/5.0\r\nAccept: */*\r\nConnection: keep-alive\r\n\r\n",
            self.host
        );
        self.s.write_all(req.as_bytes())?;
        self.s.flush()?;
        let mut h = Vec::with_capacity(1024);
        while !h.ends_with(b"\r\n\r\n") {
            if h.len() > 1 << 16 {
                return Err(io::Error::other("hdr"));
            }
            h.push(self.byte()?);
        }
        let t = String::from_utf8_lossy(&h);
        let mut ls = t.split("\r\n");
        let status = ls.next().and_then(|l| l.split(' ').nth(1)).and_then(|s| s.parse().ok()).ok_or_else(|| io::Error::other("status"))?;
        let (mut len, mut loc, mut head, mut head_ms, mut chunked) = (None, None, None, None, false);
        for l in ls {
            if let Some((k, v)) = l.split_once(':') {
                let v = v.trim();
                if k.eq_ignore_ascii_case("content-length") {
                    len = v.parse().ok();
                } else if k.eq_ignore_ascii_case("location") {
                    loc = Some(v.to_owned());
                } else if k.eq_ignore_ascii_case("x-head-seqnum") {
                    head = v.parse().ok();
                } else if k.eq_ignore_ascii_case("x-head-time-millis") {
                    head_ms = v.parse().ok();
                } else if k.eq_ignore_ascii_case("transfer-encoding") && v.eq_ignore_ascii_case("chunked") {
                    chunked = true;
                }
            }
        }
        Ok(Resp { status, len, loc, head, head_ms, chunked })
    }

    #[inline]
    fn byte(&mut self) -> io::Result<u8> {
        if self.rp == self.rl {
            // délai de lecture de 300 ms sur le socket : on tolère jusqu'à ~6 s d'attente des en-têtes
            let mut tries = 0;
            self.rl = loop {
                match self.s.read(&mut self.rb) {
                    Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) && tries < self.wait => tries += 1,
                    r => break r?,
                }
            };
            self.rp = 0;
            if self.rl == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        let b = self.rb[self.rp];
        self.rp += 1;
        Ok(b)
    }

    /// Une ligne d'en-tête de morceau (sans CR/LF).
    fn line(&mut self) -> io::Result<String> {
        let mut l = Vec::with_capacity(16);
        loop {
            match self.byte()? {
                10 => break,
                13 => {}
                b => l.push(b),
            }
        }
        Ok(String::from_utf8_lossy(&l).into_owned())
    }

    /// Taille du prochain morceau d'un corps « chunked » (0 = fin, trailers consommés).
    pub fn chunk(&mut self) -> io::Result<u64> {
        let mut h = self.line()?;
        if h.trim().is_empty() {
            h = self.line()?; // fin de ligne du morceau précédent
        }
        let n = u64::from_str_radix(h.trim().split(';').next().unwrap_or(""), 16).map_err(|_| io::Error::other("taille de morceau invalide"))?;
        if n == 0 {
            while !self.line()?.is_empty() {}
        }
        Ok(n)
    }

    /// Lit et jette n octets de corps (pour garder la connexion réutilisable).
    pub fn drain(&mut self, mut n: u64) -> io::Result<()> {
        let mut t = [0u8; 4096];
        while n > 0 {
            let k = self.body(&mut t[..n.min(4096) as usize])?;
            n -= k as u64;
        }
        Ok(())
    }

    pub fn body(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if self.rp < self.rl {
            let n = dst.len().min(self.rl - self.rp);
            dst[..n].copy_from_slice(&self.rb[self.rp..self.rp + n]);
            self.rp += n;
            return Ok(n);
        }
        let n = self.s.read(dst)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(n)
    }
}

/// Adresse du serveur telle que saisie (« 192.168.1.124 », « ultimate-agent-tube.local:47820 », « http://…/ »,
/// « https://tube.exemple.fr ») : « hôte:port » (port 47820 par défaut) en clair, « https://hôte:port » (443 par
/// défaut) en HTTPS (accès public derrière un proxy comme nginx).
pub fn srv_norm(s: &str) -> String {
    let s = s.trim();
    // hors du réseau local, HTTPS obligatoire : « uat.exemple.fr » (ou « http://uat.exemple.fr ») -> https://
    let bare = s.trim_start_matches("http://").split('/').next().unwrap_or("");
    let host = bare.rsplit_once(':').filter(|(a, p)| !a.is_empty() && p.parse::<u16>().is_ok()).map_or(bare, |x| x.0);
    let local = host.ends_with(".local") || host == "localhost" || !host.contains('.') || host.parse::<Ipv4Addr>().is_ok_and(|a| a.is_private() || a.is_loopback() || a.is_link_local() || (a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64));
    let s = if !s.starts_with("https://") && !local && !host.is_empty() { format!("https://{bare}") } else { s.to_owned() };
    let s = s.as_str();
    if let Some(h) = s.strip_prefix("https://") {
        let h = h.split('/').next().unwrap_or("");
        return if h.rsplit_once(':').is_some_and(|(a, p)| !a.is_empty() && p.parse::<u16>().is_ok()) { format!("https://{h}") } else { format!("https://{h}:443") };
    }
    let s = s.trim_start_matches("http://").split('/').next().unwrap_or("");
    if s.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok()) { s.to_owned() } else { format!("{s}:47820") }
}

/// Adresse lisible du serveur (sans le port par défaut).
pub fn srv_show(srv: &str) -> String {
    srv.trim_end_matches(":47820").trim_end_matches(":443").to_owned()
}

/// Serveur changé en cours de route (accueil, Paramètres) : (ancienne adresse, nouvelle). Les fils lancés avec
/// l'ancienne (miniatures…) passent ainsi sur la nouvelle.
static ALIAS: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub fn srv_alias(old: &str, new: &str) {
    *ALIAS.lock().unwrap() = (old != new).then(|| (old.to_owned(), new.to_owned()));
}

fn srv_real(srv: &str) -> String {
    match &*ALIAS.lock().unwrap() {
        Some((o, n)) if o == srv => n.clone(),
        _ => srv.to_owned(),
    }
}

/// Noms « .local » déjà résolus (mDNS) : (adresse, instant de la résolution).
static MDNS: std::sync::Mutex<Option<std::collections::HashMap<String, (Ipv4Addr, std::time::Instant)>>> = std::sync::Mutex::new(None);

/// Résolution mDNS d'un nom « .local » (Android 10 ne la fait pas) : question envoyée au groupe 224.0.0.251:5353
/// depuis un port quelconque, le répondeur (avahi) répond directement à ce port. Gardée 10 min.
fn mdns(host: &str) -> io::Result<Ipv4Addr> {
    let now = std::time::Instant::now();
    if let Some((ip, t)) = MDNS.lock().unwrap().get_or_insert_default().get(host).copied() {
        if now.duration_since(t).as_secs() < 600 {
            return Ok(ip);
        }
    }
    let mut last = io::Error::other("pas de réponse mDNS");
    for _ in 0..3 {
        match query_a(host, SocketAddr::from(([224, 0, 0, 251], 5353))) {
            Ok((ip, _)) => {
                crate::l!("mDNS : {host} → {ip} en {} ms", now.elapsed().as_millis());
                MDNS.lock().unwrap().get_or_insert_default().insert(host.to_owned(), (ip, now));
                return Ok(ip);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Flux vers le serveur : TCP en clair (réseau local) ou TLS (« https:// », accès public).
pub trait Rw: Read + Write + Send {}
impl<T: Read + Write + Send> Rw for T {}

/// Connexion au serveur : « https://hôte:port » en TLS (certificats publics), sinon en clair.
fn open_srv(srv: &str) -> io::Result<Box<dyn Rw>> {
    match srv.strip_prefix("https://") {
        Some(hp) => {
            let t = connect_srv(hp)?;
            t.set_nodelay(true)?;
            t.set_read_timeout(Some(std::time::Duration::from_secs(40)))?;
            let host = hp.rsplit_once(':').map_or(hp, |x| x.0).to_owned();
            let name = ServerName::try_from(host).map_err(|e| io::Error::other(e.to_string()))?;
            let c = ClientConnection::new(cfg(), name).map_err(|e| io::Error::other(e.to_string()))?;
            Ok(Box::new(StreamOwned::new(c, t)))
        }
        None => {
            let t = connect_srv(srv)?;
            t.set_nodelay(true)?;
            t.set_read_timeout(Some(std::time::Duration::from_secs(40)))?;
            Ok(Box::new(t))
        }
    }
}

/// Valeur de l'en-tête Host : hôte seul (port par défaut omis).
fn host_hdr(srv: &str) -> String {
    match srv.strip_prefix("https://") {
        Some(hp) => hp.trim_end_matches(":443").to_owned(),
        None => srv.to_owned(),
    }
}

/// Dossier de l'appli, clé d'accès (graine, clé publique) et jeton de session du serveur.
static BASE: OnceLock<String> = OnceLock::new();
/// Accès au serveur retiré (TV révoquée) : signalé une fois, remis à zéro quand un serveur est de nouveau choisi.
pub static REVOKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static AKEY: std::sync::Mutex<Option<([u8; 32], [u8; 32])>> = std::sync::Mutex::new(None);
static TOKEN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect::<Option<Vec<u8>>>()).flatten()
}

/// Dossier de l'appli : clé d'accès et jeton gardés (srvkey.txt, srvtok.txt).
pub fn set_base(base: &str) {
    let _ = BASE.set(base.to_owned());
    if let Some(k) = std::fs::read_to_string(format!("{base}/srvkey.txt")).ok().and_then(|s| unhex(s.trim())).filter(|v| v.len() == 64) {
        let (a, b) = k.split_at(32);
        *AKEY.lock().unwrap() = Some((a.try_into().unwrap(), b.try_into().unwrap()));
    }
    if let Ok(t) = std::fs::read_to_string(format!("{base}/srvtok.txt")) {
        *TOKEN.lock().unwrap() = t.trim().chars().filter(|c| c.is_ascii_hexdigit()).take(64).collect();
    }
}

/// Clé d'accès choisie (None : aucune) : gardée, l'ancien jeton oublié.
pub fn set_key(k: Option<([u8; 32], [u8; 32])>) {
    let base = BASE.get().cloned().unwrap_or_default();
    match k {
        Some((s, p)) => {
            let _ = std::fs::write(format!("{base}/srvkey.txt"), hex(&s) + &hex(&p));
        }
        None => {
            let _ = std::fs::remove_file(format!("{base}/srvkey.txt"));
        }
    }
    *AKEY.lock().unwrap() = k;
    TOKEN.lock().unwrap().clear();
    let _ = std::fs::remove_file(format!("{base}/srvtok.txt"));
}

/// Connexion au serveur avec une clé (défi signé) : jeton de session gardé ; Ok(nom de la clé sur le serveur).
pub fn login_with(srv: &str, seed: &[u8; 32], public: &[u8; 32]) -> Result<String, String> {
    let ch = raw(srv, "GET", "/v1/auth/challenge", None, false).map_err(|e| format!("serveur injoignable ({e})"))?;
    let c = body_ok(&ch)?.lines().find_map(|l| l.strip_prefix("c ")).map(|c| c.trim().to_owned()).ok_or("défi absent")?;
    let dev = TVID.get().cloned().unwrap_or_default();
    let sig = crate::key::sign(seed, public, format!("ut-auth\n{c}\n{dev}").as_bytes()).ok_or("clé invalide")?;
    let body = format!("k {}\ns {}\nc {c}\nd {dev}\n", crate::key::b64_enc(public), crate::key::b64_enc(&sig));
    let r = raw(srv, "POST", "/v1/auth/login", Some(&body), false).map_err(|e| format!("serveur injoignable ({e})"))?;
    let t = body_ok(&r)?;
    let tok: String = t.lines().find_map(|l| l.strip_prefix("t ")).unwrap_or("").trim().to_owned();
    if tok.len() != 64 {
        return Err("jeton absent".into());
    }
    *TOKEN.lock().unwrap() = tok.clone();
    if let Some(b) = BASE.get() {
        let _ = std::fs::write(format!("{b}/srvtok.txt"), &tok);
    }
    Ok(t.lines().find_map(|l| l.strip_prefix("n ")).unwrap_or("").trim().to_owned())
}

/// Serveur du réseau local (pas de demande d'accès) : adresse IPv4 privée, nom « .local », ou nom résolu vers une
/// adresse privée.
pub fn is_local(srv: &str) -> bool {
    let hp = srv.strip_prefix("https://").unwrap_or(srv);
    let h = hp.rsplit_once(':').map_or(hp, |x| x.0);
    if h.ends_with(".local") || h == "localhost" {
        return true;
    }
    let priv_ = |a: Ipv4Addr| a.is_private() || a.is_loopback() || a.is_link_local() || (a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64);
    if let Ok(a) = h.parse::<Ipv4Addr>() {
        return priv_(a);
    }
    (h, 1u16).to_socket_addrs().ok().and_then(|mut it| it.find_map(|a| match a.ip() { std::net::IpAddr::V4(v) => Some(v), _ => None })).is_some_and(priv_)
}

/// Accès déjà accordé sur ce serveur : la clé gardée s'y connecte.
pub fn login_saved(srv: &str) -> bool {
    let k = *AKEY.lock().unwrap();
    k.is_some_and(|(s, p)| login_with(srv, &s, &p).is_ok())
}

/// En-têtes de l'appli sur les routes de connexion (accès public) : valeur fixe (filtre du WAF Cloudflare) et
/// signature HMAC-SHA256 de « méthode, chemin, heure » (clés gardées hors du dépôt : secrets/app_keys.txt au build).
fn app_sig(method: &str, path: &str) -> String {
    let (h, k) = (option_env!("UT_APP_HDR").unwrap_or(""), option_env!("UT_APP_HMAC").unwrap_or(""));
    if k.is_empty() {
        return String::new();
    }
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let tag = ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, k.as_bytes()), format!("{method}\n{path}\n{ts}").as_bytes());
    format!("X-UT-App: {h}\r\nX-UT-Sig: {ts} {}\r\n", hex(tag.as_ref()))
}

/// Preuve de travail d'une demande d'accès : nombre n tel que SHA-256(« défi:n ») commence par `bits` bits nuls.
fn pow(c: &str, bits: u32) -> u64 {
    (0u64..)
        .find(|n| {
            let d = ring::digest::digest(&ring::digest::SHA256, format!("{c}:{n}").as_bytes());
            u32::from_be_bytes(d.as_ref()[..4].try_into().unwrap()).leading_zeros() >= bits
        })
        .unwrap_or(0)
}

/// Demande d'accès : défi du serveur, preuve de travail (difficulté « b » donnée par le serveur), puis clé publique
/// et « prénom@modèle » envoyés ; Ok(état : pending, accepted, blocked…).
pub fn access_request(srv: &str, public: &[u8; 32], who: &str) -> Result<String, String> {
    let dev = TVID.get().cloned().unwrap_or_default();
    let ch = raw(srv, "GET", "/v1/auth/challenge", None, false).map_err(|_| "Serveur injoignable".to_owned())?;
    let ch = body_ok(&ch)?;
    let c = ch.lines().find_map(|l| l.strip_prefix("c ")).unwrap_or("").trim().to_owned();
    let bits: u32 = ch.lines().find_map(|l| l.strip_prefix("b ")).and_then(|b| b.trim().parse().ok()).unwrap_or(0).min(28);
    let n = pow(&c, bits);
    let body = format!("k {}\nn {}\nd {dev}\nc {c}\np {n}\n", hex(public), who.replace('\n', " "));
    let r = raw(srv, "POST", "/v1/auth/request", Some(&body), false).map_err(|_| "Serveur injoignable".to_owned())?;
    Ok(body_ok(&r)?.lines().find_map(|l| l.strip_prefix("s ")).unwrap_or("").trim().to_owned())
}

/// État d'une demande d'accès (clé publique).
pub fn access_status(srv: &str, public: &[u8; 32]) -> Result<String, String> {
    let r = raw(srv, "GET", &format!("/v1/auth/status?k={}", hex(public)), None, false).map_err(|e| e.to_string())?;
    Ok(body_ok(&r)?.lines().find_map(|l| l.strip_prefix("s ")).unwrap_or("").trim().to_owned())
}

/// Corps d'une réponse 200, sinon le message d'erreur du serveur.
fn body_ok(b: &[u8]) -> Result<String, String> {
    let i = b.windows(4).position(|w| w == b"\r\n\r\n").ok_or("réponse invalide")?;
    let t = String::from_utf8_lossy(&b[i + 4..]).into_owned();
    if b.starts_with(b"HTTP/1.1 200") {
        return Ok(t);
    }
    // réponse du serveur (« e message ») ; sinon page d'erreur du proxy (nginx, Cloudflare) : message lisible
    let code: u16 = String::from_utf8_lossy(b.get(9..12).unwrap_or(b"")).parse().unwrap_or(0);
    let t = t.trim();
    Err(if t.starts_with("e ") {
        t[2..].to_owned()
    } else {
        match code {
            502..=504 | 520..=530 => "Serveur momentanément indisponible (redémarrage ?), réessayez dans un instant".into(),
            403 => "Accès refusé par le serveur (appli à mettre à jour ?)".into(),
            429 => "Trop d'essais, patientez quelques minutes".into(),
            404 => "Adresse introuvable : ce n'est pas un serveur Ultimate Agent Tube".into(),
            _ => format!("Réponse inattendue du serveur (code {code})"),
        }
    })
}

/// Requête brute au serveur (réponse entière, en-têtes compris).
fn raw(srv: &str, method: &str, path: &str, body: Option<&str>, auth: bool) -> io::Result<Vec<u8>> {
    let mut s = open_srv(srv)?;
    let tok = if auth { TOKEN.lock().unwrap().clone() } else { String::new() };
    let mut ah = if tok.is_empty() { String::new() } else { format!("Authorization: Bearer {tok}\r\n") };
    if path.starts_with("/v1/auth/") {
        ah += &app_sig(method, path.split('?').next().unwrap_or(path));
    }
    match body {
        Some(b) => write!(s, "{method} {path} HTTP/1.1\r\nHost: {}\r\n{}{ah}Content-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", host_hdr(srv), tv_hdr(), b.len())?,
        None => write!(s, "{method} {path} HTTP/1.1\r\nHost: {}\r\n{}{ah}Connection: close\r\n\r\n", host_hdr(srv), tv_hdr())?,
    }
    s.flush()?;
    let mut b = Vec::with_capacity(64 << 10);
    // TLS : une fermeture sans « close_notify » (proxy) n'est pas une erreur une fois la réponse reçue
    match s.read_to_end(&mut b) {
        Err(e) if b.is_empty() => return Err(e),
        _ => {}
    }
    Ok(b)
}

/// Requête au serveur avec la session : refusée (401) alors qu'une clé est configurée -> connexion puis un essai de plus.
fn call(srv: &str, method: &str, path: &str, body: Option<&str>) -> io::Result<Vec<u8>> {
    let b = raw(srv, method, path, body, true)?;
    if b.starts_with(b"HTTP/1.1 401") {
        let k = *AKEY.lock().unwrap();
        if let Some((s, p)) = k {
            match login_with(srv, &s, &p) {
                Ok(n) => {
                    crate::l!("serveur : connecté avec la clé « {n} »");
                    return raw(srv, method, path, body, true);
                }
                Err(e) => {
                    crate::l!("serveur : connexion par clé refusée ({e})");
                    // accès retiré dans le panneau : retour à l'écran d'accueil (une seule fois)
                    if (e.contains("révoqué") || e.contains("non autorisée")) && !REVOKED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        crate::l!("serveur : accès retiré, retour à l'écran d'accueil demandé");
                        crate::ui::send(crate::ui::Ev::Revoked);
                    }
                }
            }
        }
    }
    Ok(b)
}

/// Connexion au serveur (« hôte:port ») : nom « .local » résolu en mDNS, 4 s au plus pour se connecter.
fn connect_srv(srv: &str) -> io::Result<TcpStream> {
    let (h, p) = srv.rsplit_once(':').ok_or_else(|| io::Error::other("adresse sans port"))?;
    let port: u16 = p.parse().map_err(|_| io::Error::other("port invalide"))?;
    let addr = if h.ends_with(".local") {
        SocketAddr::from((mdns(h)?, port))
    } else {
        (h, port).to_socket_addrs()?.find(|a| a.is_ipv4()).ok_or_else(|| io::Error::other("adresse introuvable"))?
    };
    TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(4))
}

/// Le serveur répond-il, et est-ce bien Ultimate Agent Tube ? Ok(version) / Err(raison, en clair).
pub fn srv_hello(srv: &str) -> Result<String, String> {
    match http(srv, "/v1/hello") {
        Ok(b) => {
            let t = String::from_utf8_lossy(&b).trim().to_owned();
            t.strip_prefix("ultimate-agent-tube").map(|v| v.trim().to_owned()).ok_or_else(|| "Ce serveur n'est pas Ultimate Agent Tube".to_owned())
        }
        Err(e) if e.starts_with("serveur injoignable") => Err("Serveur injoignable à cette adresse".to_owned()),
        Err(_) => Err("Ce serveur n'est pas Ultimate Agent Tube".to_owned()),
    }
}

/// GET HTTP clair vers le serveur ut-agent (réseau local). Corps si 200, sinon le message d'erreur du serveur.
/// POST au serveur avec un corps texte (session web de l'historique : jamais dans l'adresse).
pub fn http_post(srv: &str, path: &str, body: &str) -> Result<String, String> {
    let srv = srv_real(srv);
    let srv = srv.as_str();
    let da = DA.load(std::sync::atomic::Ordering::Relaxed);
    let path = if da > 0 { format!("{path}{}da={da}", if path.contains('?') { '&' } else { '?' }) } else { path.to_owned() };
    let r = call(srv, "POST", &path, Some(body)).map_err(|e| format!("serveur injoignable ({e})"))?;
    body_ok(&r)
}

/// Image (miniature, avatar) : jusqu'à 4 essais (1, 3 puis 8 s d'attente) si le serveur est injoignable ou
/// répond une erreur passagère (redémarrage, 502) ; « introuvable » n'est pas réessayé.
pub fn http_img(srv: &str, path: &str) -> Result<Vec<u8>, String> {
    let mut r = http(srv, path);
    for w in [1, 3, 8] {
        match &r {
            Err(e) if !e.contains("introuvable") => std::thread::sleep(std::time::Duration::from_secs(w)),
            _ => break,
        }
        r = http(srv, path);
    }
    r
}

pub fn http(srv: &str, path: &str) -> Result<Vec<u8>, String> {
    let srv = srv_real(srv);
    let srv = srv.as_str();
    let da = DA.load(std::sync::atomic::Ordering::Relaxed);
    let path = if da > 0 { format!("{path}{}da={da}", if path.contains('?') { '&' } else { '?' }) } else { path.to_owned() };
    let b = match call(srv, "GET", &path, None) {
        Ok(b) => b,
        Err(e) => {
            crate::l!("serveur {srv} : {e}");
            return Err(format!("serveur injoignable ({e})"));
        }
    };
    let i = b.windows(4).position(|w| w == b"\r\n\r\n").ok_or("réponse invalide")?;
    if !b.starts_with(b"HTTP/1.1 200") {
        let m = String::from_utf8_lossy(&b[i + 4..]).trim().trim_start_matches("e ").to_owned();
        crate::l!("serveur {path} : {m}");
        return Err(m);
    }
    Ok(b[i + 4..].to_vec())
}

/// Origine de chaque adresse googlevideo (serveur, requête /v1/play) : après des refus 403 à répétition, le
/// lecteur en redemande de neuves pour le même format et reprend au même octet.
static ORIGIN: std::sync::Mutex<Option<std::collections::HashMap<String, (String, String)>>> = std::sync::Mutex::new(None);

/// Retient la requête /v1/play d'où viennent ces adresses (refresh_url). Rappelé au lancement de la lecture :
/// le préchargement résout des dizaines de vidéos et vide la table au-delà de 200 entrées, la vidéo lancée
/// pouvait ne plus y être (403 dès le départ, pas d'adresse neuve : écran noir à 0 s).
pub fn note_origin(srv: &str, id: &str, dev: &str, caps: &str, urls: [Option<&str>; 2]) {
    let mut g = ORIGIN.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 200 {
        // vidéo en cours gardée (sinon plus d'adresse neuve possible pour elle : flux abandonné)
        let keep: Vec<(String, String)> = crate::cur_pair().into_iter().flat_map(|(v, a)| [v, a]).filter_map(|u| m.get(&u).cloned()).collect();
        m.retain(|_, o| keep.contains(o));
    }
    for u in urls.into_iter().flatten().filter(|u| !u.ends_with("#L")) {
        m.insert(u.to_owned(), (srv.to_owned(), format!("/v1/play?id={id}&dev={dev}&{caps}")));
    }
}

/// L'IP publique a changé (adresses neuves pour une autre IP) : toutes les résolutions gardées sont mortes.
pub static IP_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Adresses déjà renouvelées : ancienne → neuve (vidéo ET son d'un coup, partagé entre téléchargeurs).
static RENEWED: std::sync::Mutex<Option<std::collections::HashMap<String, (String, std::time::Instant)>>> = std::sync::Mutex::new(None);
/// Un seul renouvellement à la fois : les autres téléchargeurs attendent puis reprennent son résultat
/// (avant : 2 téléchargeurs vidéo + le son demandaient chacun, 3 requêtes à YouTube pour un même refus).
static RENEWING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Adresse neuve pour le même fichier (même itag, même taille) que `old`, demandée au serveur sans son cache.
/// None : serveur injoignable après plusieurs essais, origine inconnue, ou autre fichier chez YouTube (réencodé :
/// la lecture est alors relancée à la même position, via crate::want_recover).
pub fn refresh_url(old: &str) -> Option<String> {
    let _one = RENEWING.lock().unwrap();
    // déjà renouvelée à l'instant par un autre flux (vidéo et son tombent ensemble) : même réponse. Plus vieille,
    // elle peut être morte à son tour (session refusée par YouTube) : avant, elle resservait sans fin sans que le
    // serveur soit consulté (son jamais revenu, relances toutes les 10 s)
    if let Some((n, _)) = RENEWED.lock().unwrap().as_ref().and_then(|m| m.get(old)).filter(|e| e.1.elapsed() < std::time::Duration::from_secs(10)).cloned() {
        return Some(n);
    }
    let Some((srv, path)) = ORIGIN.lock().unwrap().as_ref().and_then(|m| m.get(old)).cloned() else {
        crate::l!("adresses neuves : origine inconnue");
        return None;
    };
    // serveur redémarré, Wi-Fi coupé un instant : on réessaie (0,5 + 1 + 2 s) avant de laisser tomber
    let mut body = None;
    for k in 0..4 {
        match http(&srv, &format!("{path}&fresh=1")) {
            Ok(b) => {
                body = Some(b);
                break;
            }
            Err(e) => {
                crate::l!("adresses neuves : {e} (essai {})", k + 1);
                if k < 3 {
                    std::thread::sleep(std::time::Duration::from_millis(500 << k));
                }
            }
        }
    }
    let body = String::from_utf8_lossy(&body?).into_owned();
    let news: Vec<&str> = body.lines().filter(|l| l.starts_with("v ") || l.starts_with("a ")).filter_map(|l| l.rsplit(' ').next()).collect();
    // même format ET même fichier (taille) : YouTube réencode parfois une vidéo (index différent) ; reprendre « au
    // même octet » dans un autre fichier donnait des données décalées (son jamais reparti, image figée)
    let same = |o: &str, n: &str| param(n, "itag") == param(o, "itag") && param(n, "clen") == param(o, "clen");
    {
        let mut og = ORIGIN.lock().unwrap();
        let om = og.get_or_insert_default();
        // toutes les adresses de cette requête (vidéo et son, générations précédentes) renouvelées d'un coup
        let olds: Vec<String> = om.iter().filter(|(_, o)| o.0 == srv && o.1 == path).map(|(u, _)| u.clone()).collect();
        let mut rg = RENEWED.lock().unwrap();
        let rm = rg.get_or_insert_default();
        if rm.len() > 400 {
            rm.clear();
        }
        for o in &olds {
            if let Some(n) = news.iter().find(|n| same(o, n)) {
                rm.insert(o.clone(), (n.to_string(), std::time::Instant::now()));
                crate::cur_renew(o, n);
            }
        }
        for n in &news {
            om.insert(n.to_string(), (srv.clone(), path.clone()));
        }
    }
    if let Some(n) = news.first().filter(|n| param(n, "ip").is_some() && param(n, "ip") != param(old, "ip")) {
        crate::l!("adresses neuves : IP publique changée ({:?} → {:?})", param(old, "ip"), param(n, "ip"));
        IP_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let nu = RENEWED.lock().unwrap().as_ref().and_then(|m| m.get(old)).map(|e| e.0.clone());
    if nu.is_none() {
        crate::l!("adresses neuves : autre fichier pour l'itag {:?}", param(old, "itag"));
        crate::want_recover(old, "fichier changé chez YouTube");
    }
    nu
}

/// Demande au serveur les URL de la vidéo. Renvoie (titre, url vidéo, url audio).
pub fn resolve(srv: &str, id: &str, dev: &str, caps: &str) -> Result<Res, String> {
    // capacités de cette TV (MT9632) : AV1, VP9 puis H.264 (vidéos fraîches) en matériel, 4K60, pas de HDR
    let b = http(srv, &format!("/v1/play?id={id}&dev={dev}&{caps}"))?;
    let body = String::from_utf8_lossy(&b);
    let (mut d, mut v, mut a, mut mime, mut w, mut h, mut color, mut seg, mut dvr) = (0i64, None, None, String::new(), 0, 0, 0, 5000i64, 0i64);
    let (mut loud, mut exp) = (0f32, 0i64);
    let (mut vcodec, mut acodec, mut fps, mut vclen) = (String::new(), String::new(), 0i32, 0u64);
    let mut quals = Vec::new();
    let (mut tracks, mut atrack, mut adub) = (Vec::new(), String::new(), false);
    for l in body.lines() {
        match l.split_once(' ') {
            Some(("d", x)) => d = x.trim().parse().unwrap_or(0),
            Some(("v", x)) => {
                // v itag mime codec w h fps clen url
                let f: Vec<&str> = x.split(' ').collect();
                v = f.last().map(|s| s.to_string());
                let c = f.get(2).copied().unwrap_or("");
                mime = if c.starts_with("av01") { "video/av01" } else if c.starts_with("vp9") || c.starts_with("vp09") { "video/x-vnd.on2.vp9" } else { "video/avc" }.into();
                w = f.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
                h = f.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
                vcodec = c.to_owned();
                fps = f.get(5).and_then(|s| s.parse().ok()).unwrap_or(0);
                vclen = f.get(6).and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            Some(("a", x)) => {
                // a itag mime codec clen url
                a = x.rsplit(' ').next().map(str::to_owned);
                acodec = x.split(' ').nth(2).unwrap_or("").to_owned();
            }
            Some(("g", x)) => loud = x.trim().parse().unwrap_or(0.0),
            // validité restante des adresses (s), d'après le serveur
            Some(("e", x)) => exp = x.trim().parse::<i64>().map_or(0, |e| unix_s() + e),
            Some(("q", x)) => quals = x.trim().split(',').filter_map(|s| s.parse().ok()).collect(),
            Some(("A", x)) => {
                let f: Vec<&str> = x.split('\t').collect();
                if f.len() >= 3 {
                    tracks.push((f[0].to_owned(), f[1].to_owned(), f[2].trim() == "1"));
                }
            }
            Some(("k", x)) => atrack = x.trim().to_owned(),
            Some(("D", x)) => adub = x.trim() == "1",
            Some(("x", x)) => color = if x.trim() == "hlg" { 2 } else { 1 },
            // L durée_segment_s dvr fenêtre_s
            Some(("L", x)) => {
                let f: Vec<i64> = x.split(' ').filter_map(|s| s.trim().parse().ok()).collect();
                seg = f.first().copied().unwrap_or(5).max(1) * 1000;
                // le drapeau DVR de YouTube est ignoré : même « désactivé », googlevideo sert les anciens segments
                // (un segment sorti de la fenêtre renvoie au bord du direct)
                dvr = f.get(2).copied().filter(|m| *m > 0).unwrap_or(4 * 3600) * 1000;
            }
            _ => {}
        }
    }
    note_origin(srv, id, dev, caps, [v.as_deref(), a.as_deref()]);
    // serveur plus ancien : expiration lue dans l'adresse (horloge de la TV)
    if exp == 0 {
        exp = v.as_deref().and_then(|u| param(u, "expire")).and_then(|e| e.parse().ok()).unwrap_or(0);
    }
    Ok(Res { dur: d, v: v.ok_or("pas de vidéo")?, a: a.ok_or("pas d'audio")?, mime, w, h, color, seg, dvr, loud, vcodec, acodec, fps, vclen, quals, tracks, atrack, adub, exp })
}
