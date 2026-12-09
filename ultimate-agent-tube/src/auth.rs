//! Accès public (Internet, derrière un proxy HTTPS comme nginx) : authentification par clé Ed25519.
//!
//! - `data/authorized_keys` : une clé publique par ligne, au format d'OpenSSH (`ssh-ed25519 AAAA… nom`), comme
//!   `~/.ssh/authorized_keys`. Relu dès qu'il change : retirer une ligne coupe aussitôt l'accès de cette clé (ses
//!   sessions sont refusées à la requête suivante). Lignes vides et `#` ignorées.
//! - Connexion : la TV demande un défi (`/v1/auth/challenge`, aléatoire, 2 min, usage unique), le signe avec sa clé
//!   privée (message `ut-auth\n<défi>\n<dev>`) et l'envoie (`/v1/auth/login`) avec sa clé publique ; si la clé est
//!   autorisée et la signature valide, le serveur donne un jeton de session (256 bits aléatoires, 30 jours glissants),
//!   à présenter ensuite à chaque requête (`Authorization: Bearer …`).
//! - Requête publique = arrivée par le proxy (en-tête `X-Forwarded-For` / `X-Real-IP` / `Forwarded`), ou toutes si
//!   `auth_all = 1` dans data/server.txt. Le réseau local direct reste ouvert comme avant (TV existantes).
//! - Trop d'échecs depuis une même adresse (20 en 10 min) : refus 15 min.
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ED25519, UnparsedPublicKey};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

const KEYS: &str = "data/authorized_keys";
const TTL: Duration = Duration::from_secs(30 * 86400);

/// Clé autorisée : (clé publique brute 32 octets, nom).
type Keys = Vec<([u8; 32], String)>;
static KCACHE: Mutex<Option<(SystemTime, Keys)>> = Mutex::new(None);
/// Défis en attente : défi -> date.
static CHAL: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
/// Sessions : jeton -> (clé publique, nom de la clé, dernier usage).
static SESS: Mutex<Option<HashMap<String, ([u8; 32], String, Instant)>>> = Mutex::new(None);
/// Échecs par adresse : (nombre, début de la fenêtre, bloquée jusqu'à).
static FAIL: Mutex<Option<HashMap<String, (u32, Instant, Option<Instant>)>>> = Mutex::new(None);

fn rand_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    let _ = SystemRandom::new().fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Base64 standard (clés OpenSSH), sans dépendance ; None si invalide.
pub fn b64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Clé publique Ed25519 brute d'une ligne `ssh-ed25519 AAAA… [nom]`.
fn parse_line(l: &str) -> Option<([u8; 32], String)> {
    let mut it = l.split_whitespace();
    if it.next()? != "ssh-ed25519" {
        return None;
    }
    let blob = b64(it.next()?)?;
    // blob : chaîne « ssh-ed25519 » puis chaîne de 32 octets (longueurs sur 4 octets)
    let n = u32::from_be_bytes(blob.get(0..4)?.try_into().ok()?) as usize;
    if blob.get(4..4 + n)? != b"ssh-ed25519" {
        return None;
    }
    let p = 4 + n;
    let m = u32::from_be_bytes(blob.get(p..p + 4)?.try_into().ok()?) as usize;
    let k: [u8; 32] = blob.get(p + 4..p + 4 + m)?.try_into().ok()?;
    let name = it.collect::<Vec<_>>().join(" ");
    Some((k, if name.is_empty() { "sans nom".into() } else { name }))
}

/// Clés autorisées, relues quand le fichier change.
fn keys() -> Keys {
    let mt = std::fs::metadata(KEYS).and_then(|m| m.modified()).ok();
    let mut g = KCACHE.lock().unwrap();
    if let (Some(mt), Some((t, k))) = (mt, g.as_ref()) {
        if *t == mt {
            return k.clone();
        }
    }
    let s = std::fs::read_to_string(KEYS).unwrap_or_default();
    let k: Keys = s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(parse_line).collect();
    if mt.is_some() {
        println!("clés d'accès : {} clé(s) dans {KEYS}", k.len());
    }
    *g = Some((mt.unwrap_or(SystemTime::UNIX_EPOCH), k.clone()));
    k
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn b64_enc(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}

/// Clés autorisées : (clé publique hex, nom).
pub fn keys_list() -> Vec<(String, String)> {
    keys().into_iter().map(|(k, n)| (hex(&k), n)).collect()
}

/// Nom d'une clé autorisée (hex), None si elle ne l'est pas.
pub fn key_name(k: &str) -> Option<String> {
    keys().into_iter().find(|(x, _)| hex(x) == k).map(|x| x.1)
}

/// Clé publique (hex) ajoutée à authorized_keys, avec son commentaire « prénom@modèle ».
pub fn authorize(k: &str, comment: &str) -> Result<(), String> {
    let raw: Vec<u8> = (0..32).filter_map(|i| u8::from_str_radix(k.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    if raw.len() != 32 {
        return Err("clé invalide".into());
    }
    if key_name(k).is_some() {
        return Ok(());
    }
    let mut blob = Vec::with_capacity(51);
    blob.extend_from_slice(&11u32.to_be_bytes());
    blob.extend_from_slice(b"ssh-ed25519");
    blob.extend_from_slice(&32u32.to_be_bytes());
    blob.extend_from_slice(&raw);
    let c: String = comment.chars().filter(|c| !c.is_control()).collect();
    let line = format!("ssh-ed25519 {} {c}\n", b64_enc(&blob));
    use std::io::Write as _;
    std::fs::OpenOptions::new().create(true).append(true).open(KEYS).and_then(|mut f| f.write_all(line.as_bytes())).map_err(|e| e.to_string())?;
    *KCACHE.lock().unwrap() = None;
    Ok(())
}

/// Clé (hex) retirée de authorized_keys : ses sessions sont refusées aussitôt.
pub fn revoke(k: &str) -> Result<(), String> {
    let s = std::fs::read_to_string(KEYS).map_err(|e| e.to_string())?;
    let out: String = s.lines().filter(|l| parse_line(l.trim()).is_none_or(|(x, _)| hex(&x) != k)).map(|l| format!("{l}\n")).collect();
    std::fs::write(KEYS, out).map_err(|e| e.to_string())?;
    *KCACHE.lock().unwrap() = None;
    SESS.lock().unwrap().get_or_insert_default().retain(|_, s| hex(&s.0) != k);
    Ok(())
}

/// Adresse bloquée (trop d'échecs) ?
pub fn blocked(ip: &str) -> bool {
    FAIL.lock().unwrap().get_or_insert_default().get(ip).and_then(|x| x.2).is_some_and(|t| t > Instant::now())
}

/// Échec d'authentification depuis `ip` (jeton invalide, signature refusée).
pub fn fail(ip: &str) {
    let mut g = FAIL.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 10_000 {
        m.clear();
    }
    let e = m.entry(ip.to_owned()).or_insert((0, Instant::now(), None));
    if e.1.elapsed() > Duration::from_secs(600) {
        *e = (0, Instant::now(), None);
    }
    e.0 += 1;
    if e.0 >= 20 && e.2.is_none() {
        e.2 = Some(Instant::now() + Duration::from_secs(900));
        println!("accès public : {ip} bloquée 15 min (trop d'échecs)");
    }
}

/// Nouveau défi à signer.
pub fn challenge() -> String {
    let c = rand_hex(32);
    let mut g = CHAL.lock().unwrap();
    let m = g.get_or_insert_default();
    m.retain(|_, t| t.elapsed() < Duration::from_secs(120));
    if m.len() < 10_000 {
        m.insert(c.clone(), Instant::now());
    }
    format!("c {c}\nb {}\n", pow_bits())
}

/// Difficulté de la preuve de travail des demandes d'accès (bits nuls ; pow_bits dans data/server.txt, 18 par défaut).
pub fn pow_bits() -> u32 {
    crate::admin::get("pow_bits").parse().unwrap_or(18).min(28)
}

/// Défi connu, récent (2 min), consommé (usage unique).
pub fn take_challenge(c: &str) -> bool {
    CHAL.lock().unwrap().get_or_insert_default().remove(c).is_some_and(|t| t.elapsed() < Duration::from_secs(120))
}

/// Preuve de travail : SHA-256(« défi:n ») commence par `pow_bits()` bits nuls.
pub fn pow_ok(c: &str, n: &str) -> bool {
    let d = ring::digest::digest(&ring::digest::SHA256, format!("{c}:{n}").as_bytes());
    n.len() <= 20 && n.bytes().all(|b| b.is_ascii_digit()) && u32::from_be_bytes(d.as_ref()[..4].try_into().unwrap()).leading_zeros() >= pow_bits()
}

/// Signature de l'appli sur les routes de connexion (accès public) : en-tête X-UT-App égal à app_hdr et X-UT-Sig =
/// « heure hex(HMAC-SHA256(app_hmac, méthode\nchemin\nheure)) », à 5 min près. Clés dans data/server.txt (hors du
/// dépôt) ; sans app_hmac, pas de vérification.
pub fn app_ok(app: &str, sig: &str, method: &str, path: &str) -> bool {
    let k = crate::admin::get("app_hmac");
    if k.is_empty() {
        return true;
    }
    let h = crate::admin::get("app_hdr");
    if !h.is_empty() && h != app {
        return false;
    }
    let Some((ts, mac)) = sig.split_once(' ') else { return false };
    let Ok(t) = ts.parse::<u64>() else { return false };
    let now = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if t.abs_diff(now) > 300 || mac.len() != 64 || !mac.is_ascii() {
        return false;
    }
    let Some(mac) = (0..32).map(|i| u8::from_str_radix(&mac[i * 2..i * 2 + 2], 16).ok()).collect::<Option<Vec<u8>>>() else { return false };
    ring::hmac::verify(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, k.as_bytes()), format!("{method}\n{path}\n{t}").as_bytes(), &mac).is_ok()
}

/// Connexion : corps « k <clé publique base64> / s <signature base64> / c <défi> / d <dev> ».
pub fn login(body: &str, ip: &str) -> Result<String, String> {
    let get = |k: &str| body.lines().find_map(|l| l.strip_prefix(k).map(str::trim)).unwrap_or("");
    let (c, d) = (get("c "), get("d "));
    let pk: [u8; 32] = b64(get("k ")).and_then(|v| v.try_into().ok()).ok_or("clé publique invalide")?;
    let sig = b64(get("s ")).filter(|v| v.len() == 64).ok_or("signature invalide")?;
    // défi connu et récent, consommé (usage unique)
    if !take_challenge(c) {
        fail(ip);
        return Err("défi expiré, réessayez".into());
    }
    // signature d'abord : une clé valable mais retirée (TV révoquée) n'est pas une intrusion, elle ne compte pas
    // dans le blocage de l'adresse (sinon la TV révoquée bloquait toute la maison)
    let msg = format!("ut-auth\n{c}\n{d}");
    if UnparsedPublicKey::new(&ED25519, &pk).verify(msg.as_bytes(), &sig).is_err() {
        fail(ip);
        return Err("signature refusée".into());
    }
    let Some((_, name)) = keys().into_iter().find(|(k, _)| *k == pk) else {
        println!("accès public : clé inconnue depuis {ip}");
        return Err("révoqué : clé non autorisée sur ce serveur".into());
    };
    let t = rand_hex(32);
    let mut g = SESS.lock().unwrap();
    let m = g.get_or_insert_default();
    m.retain(|_, s| s.2.elapsed() < TTL);
    m.insert(t.clone(), (pk, name.clone(), Instant::now()));
    println!("accès public : connexion de « {name} » depuis {ip}");
    crate::access::note_tv_key(d, &hex(&pk));
    Ok(format!("t {t}\nn {name}\n"))
}

/// Jeton de session valable (et clé toujours autorisée) ? Prolonge la session.
pub fn check(tok: &str) -> bool {
    if tok.len() != 64 {
        return false;
    }
    let mut g = SESS.lock().unwrap();
    let m = g.get_or_insert_default();
    let Some(s) = m.get_mut(tok) else { return false };
    if s.2.elapsed() > TTL {
        m.remove(tok);
        return false;
    }
    let pk = s.0;
    s.2 = Instant::now();
    drop(g);
    if keys().iter().any(|(k, _)| *k == pk) {
        true
    } else {
        // clé retirée de authorized_keys : sessions coupées
        SESS.lock().unwrap().get_or_insert_default().retain(|_, s| s.0 != pk);
        false
    }
}

/// Routes ouvertes sans session même en accès public : santé, connexion, mises à jour de l'appli, page de liaison
/// de l'historique (protégée par son code à usage unique), pont Firefox (jeton du pont), Home Assistant (ha_key).
pub fn open_path(p: &str) -> bool {
    matches!(
        p,
        "/health" | "/v1/hello" | "/v1/auth/challenge" | "/v1/auth/login" | "/v1/auth/request" | "/v1/auth/status" | "/v1/app/version" | "/v1/app/apk" | "/v1/app/changelog" | "/" | "/link" | "/lier" | "/lier/ff" | "/link/ff" | "/v1/web/info" | "/v1/web/ff" | "/v1/web/status" | "/v1/web/push" | "/v1/web/ff/poll" | "/v1/web/ff/cancel" | "/v1/ha" | "/v1/ha/tvs" | "/v1/ha/cmd" | "/v1/ha/browse"
    )
}
