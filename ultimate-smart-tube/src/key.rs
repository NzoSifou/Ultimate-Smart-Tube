//! Clé privée OpenSSH Ed25519 (accès public au serveur) : celle de `ssh-keygen -t ed25519`, en clair ou protégée
//! par une phrase de passe (bcrypt + aes256-ctr, ou aes256-gcm@openssh.com). Collée d'un bloc dans le champ de la
//! TV : en-têtes « -----BEGIN/END… » et espaces / retours à la ligne ignorés.

/// Clé lue : graine Ed25519 (32 octets), clé publique (32 octets).
pub struct Key {
    pub seed: [u8; 32],
    pub public: [u8; 32],
}

/// Lecteur des champs du format OpenSSH (longueurs sur 4 octets, gros-boutiste).
struct Rd<'a>(&'a [u8]);

impl<'a> Rd<'a> {
    fn u32(&mut self) -> Option<u32> {
        let (a, b) = self.0.split_at_checked(4)?;
        self.0 = b;
        Some(u32::from_be_bytes(a.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
}

fn b64(s: &str) -> Option<Vec<u8>> {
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
            _ if c.is_ascii_whitespace() => continue,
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

pub fn b64_enc(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}

/// Contenu binaire d'une clé collée (sans en-têtes ni espaces).
fn blob(text: &str) -> Option<Vec<u8>> {
    let body: String = text.replace("-----BEGIN OPENSSH PRIVATE KEY-----", "").replace("-----END OPENSSH PRIVATE KEY-----", "").chars().filter(|c| !c.is_whitespace()).collect();
    let b = b64(&body)?;
    b.starts_with(b"openssh-key-v1\0").then_some(b)
}

/// La clé demande-t-elle une phrase de passe ? Err si ce n'est pas une clé OpenSSH lisible.
pub fn needs_pass(text: &str) -> Result<bool, String> {
    let b = blob(text).ok_or("Clé privée OpenSSH illisible")?;
    let mut r = Rd(&b[15..]);
    let cipher = r.bytes().ok_or("Clé privée incomplète")?;
    Ok(cipher != b"none")
}

/// Clé déchiffrée (phrase de passe vide si la clé n'en a pas).
pub fn decode(text: &str, pass: &str) -> Result<Key, String> {
    let b = blob(text).ok_or("Clé privée OpenSSH illisible")?;
    let mut r = Rd(&b[15..]);
    let bad = || "Clé privée incomplète".to_owned();
    let cipher = r.bytes().ok_or_else(bad)?.to_vec();
    let kdf = r.bytes().ok_or_else(bad)?.to_vec();
    let kopt = r.bytes().ok_or_else(bad)?.to_vec();
    if r.u32().ok_or_else(bad)? != 1 {
        return Err("Une seule clé attendue dans le fichier".into());
    }
    let _pubblob = r.bytes().ok_or_else(bad)?;
    let mut sec = r.bytes().ok_or_else(bad)?.to_vec();
    match cipher.as_slice() {
        b"none" => {}
        b"aes256-ctr" | b"aes256-gcm@openssh.com" => {
            if kdf != b"bcrypt" {
                return Err("Chiffrement de clé non pris en charge".into());
            }
            if pass.is_empty() {
                return Err("Phrase de passe requise".into());
            }
            let mut o = Rd(&kopt);
            let salt = o.bytes().ok_or_else(bad)?;
            let rounds = o.u32().ok_or_else(bad)?;
            let gcm = cipher == b"aes256-gcm@openssh.com";
            let mut kiv = [0u8; 48];
            let n = if gcm { 44 } else { 48 };
            bcrypt_pbkdf::bcrypt_pbkdf(pass.as_bytes(), salt, rounds, &mut kiv[..n]).map_err(|_| "Phrase de passe : calcul impossible".to_owned())?;
            if gcm {
                // AES-256-GCM : étiquette de 16 octets après le bloc chiffré
                use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
                let tag = r.0.get(..16).ok_or_else(bad)?;
                sec.extend_from_slice(tag);
                let k = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &kiv[..32]).map_err(|_| bad())?);
                let nonce = Nonce::try_assume_unique_for_key(&kiv[32..44]).map_err(|_| bad())?;
                let pt = k.open_in_place(nonce, Aad::empty(), &mut sec).map_err(|_| "Phrase de passe incorrecte".to_owned())?;
                sec = pt.to_vec();
            } else {
                use ctr::cipher::{KeyIvInit, StreamCipher};
                let mut c = ctr::Ctr128BE::<aes::Aes256>::new(kiv[..32].into(), kiv[32..48].into());
                c.apply_keystream(&mut sec);
            }
        }
        _ => return Err("Chiffrement de clé non pris en charge".into()),
    }
    let mut p = Rd(&sec);
    // deux valeurs de contrôle identiques : différentes = mauvaise phrase de passe
    let (c1, c2) = (p.u32().ok_or_else(bad)?, p.u32().ok_or_else(bad)?);
    if c1 != c2 {
        return Err("Phrase de passe incorrecte".into());
    }
    if p.bytes().ok_or_else(bad)? != b"ssh-ed25519" {
        return Err("Seules les clés Ed25519 sont prises en charge (ssh-keygen -t ed25519)".into());
    }
    let public: [u8; 32] = p.bytes().ok_or_else(bad)?.try_into().map_err(|_| bad())?;
    let pk = p.bytes().ok_or_else(bad)?;
    let seed: [u8; 32] = pk.get(..32).ok_or_else(bad)?.try_into().map_err(|_| bad())?;
    Ok(Key { seed, public })
}

/// Signature Ed25519 d'un message avec la graine.
pub fn sign(seed: &[u8; 32], public: &[u8; 32], msg: &[u8]) -> Option<[u8; 64]> {
    let kp = ring::signature::Ed25519KeyPair::from_seed_and_public_key(seed, public).ok()?;
    kp.sign(msg).as_ref().try_into().ok()
}
