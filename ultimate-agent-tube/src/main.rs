//! ut-agent : API home lab pour ultimate-smart-tube.
//! Squelette : écoute sur SERVER_PORT (fourni par Pelican), répond à /health.
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

fn handle(mut s: TcpStream) {
    let _ = s.set_nodelay(true);
    let mut line = String::new();
    if BufReader::new(&s).read_line(&mut line).is_err() {
        return;
    }
    let path = line.split(' ').nth(1).unwrap_or("/");
    let (code, body) = match path {
        "/health" => ("200 OK", "ok"),
        _ => ("404 Not Found", "?"),
    };
    let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn main() {
    let port: u16 = std::env::var("SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(47820);
    let l = TcpListener::bind(("0.0.0.0", port)).unwrap_or_else(|e| panic!("bind port {port}: {e}"));
    println!("ut-agent {} ({})", env!("CARGO_PKG_VERSION"), env!("UT_RUSTC"));
    println!("ut-agent prêt sur le port {port}");
    for s in l.incoming().flatten() {
        thread::spawn(move || handle(s));
    }
}
