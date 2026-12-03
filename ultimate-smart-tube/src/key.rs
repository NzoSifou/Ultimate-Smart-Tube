//! Clé d'accès au serveur hors du réseau local : paire Ed25519 créée sur la TV (« Demander l'accès »), la clé
//! publique envoyée au serveur, la graine gardée dans les fichiers privés de l'appli.

/// Nouvelle paire : (graine, clé publique).
pub fn generate() -> ([u8; 32], [u8; 32]) {
    use ring::rand::SecureRandom as _;
    use ring::signature::KeyPair as _;
    let mut seed = [0u8; 32];
    ring::rand::SystemRandom::new().fill(&mut seed).expect("aléa");
    let kp = ring::signature::Ed25519KeyPair::from_seed_unchecked(&seed).expect("graine");
    (seed, kp.public_key().as_ref().try_into().unwrap())
}

/// Signature Ed25519 d'un message avec la graine.
pub fn sign(seed: &[u8; 32], public: &[u8; 32], msg: &[u8]) -> Option<[u8; 64]> {
    let kp = ring::signature::Ed25519KeyPair::from_seed_and_public_key(seed, public).ok()?;
    kp.sign(msg).as_ref().try_into().ok()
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
