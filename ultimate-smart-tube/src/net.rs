use rustls::{ClientConfig, ClientConnection, StreamOwned, pki_types::ServerName};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::fd::AsRawFd;
use std::sync::{Arc, OnceLock};

static CFG: OnceLock<Arc<ClientConfig>> = OnceLock::new();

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
    let u = url.strip_prefix("https://").unwrap_or(url);
    let i = u.find('/').unwrap_or(u.len());
    (u[..i].to_owned(), if i < u.len() { u[i..].to_owned() } else { "/".to_owned() })
}

pub fn param<'a>(url: &'a str, k: &str) -> Option<&'a str> {
    let q = &url[url.find('?')? + 1..];
    q.split('&').find_map(|kv| kv.strip_prefix(k).and_then(|r| r.strip_prefix('=')))
}

pub struct Resp {
    pub status: u16,
    pub len: Option<u64>,
    pub loc: Option<String>,
}

pub struct Conn {
    s: StreamOwned<ClientConnection, TcpStream>,
    pub host: String,
    rb: Box<[u8]>,
    rp: usize,
    rl: usize,
}

impl Conn {
    pub fn open(host: &str) -> io::Result<Self> {
        // IPv4 forcé : les URL googlevideo sont liées à l'IP (cf. NAT IPv4 partagé avec le serveur)
        let a = (host, 443).to_socket_addrs()?.find(|a| a.is_ipv4()).ok_or_else(|| io::Error::other("no ipv4"))?;
        let t = TcpStream::connect(a)?;
        t.set_nodelay(true)?;
        unsafe {
            let v: libc::c_int = 4 << 20;
            libc::setsockopt(t.as_raw_fd(), libc::SOL_SOCKET, libc::SO_RCVBUF, &v as *const _ as *const libc::c_void, 4);
        }
        let sn = ServerName::try_from(host.to_owned()).map_err(io::Error::other)?;
        let c = ClientConnection::new(cfg(), sn).map_err(io::Error::other)?;
        Ok(Self { s: StreamOwned::new(c, t), host: host.to_owned(), rb: vec![0; 1 << 16].into_boxed_slice(), rp: 0, rl: 0 })
    }

    pub fn get(&mut self, path: &str) -> io::Result<Resp> {
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Mozilla/5.0\r\nAccept: */*\r\nConnection: keep-alive\r\n\r\n",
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
        let (mut len, mut loc) = (None, None);
        for l in ls {
            if let Some((k, v)) = l.split_once(':') {
                let v = v.trim();
                if k.eq_ignore_ascii_case("content-length") {
                    len = v.parse().ok();
                } else if k.eq_ignore_ascii_case("location") {
                    loc = Some(v.to_owned());
                }
            }
        }
        Ok(Resp { status, len, loc })
    }

    #[inline]
    fn byte(&mut self) -> io::Result<u8> {
        if self.rp == self.rl {
            self.rl = self.s.read(&mut self.rb)?;
            self.rp = 0;
            if self.rl == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        let b = self.rb[self.rp];
        self.rp += 1;
        Ok(b)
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
