use crate::buf::{Pipe, Src};
use crate::ffi::*;
use crate::mp4::Mp4;
use crate::webm::{Frame, Webm};
use crate::{STOP, ms, net, now_ns};
use std::ffi::{CStr, CString};
use std::io;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64};
use crate::jv;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{JoinHandle, sleep};
fn spawn<F: FnOnce() + Send + 'static>(n: &str, f: F) -> JoinHandle<()> { std::thread::Builder::new().name(n.into()).spawn(f).unwrap() }
use std::time::Duration;

/// Horloge maître : (temps média µs, instant CLOCK_MONOTONIC ns, en marche)
static CLOCK: Mutex<(i64, i64, bool)> = Mutex::new((0, 0, false));
static HASCLK: AtomicBool = AtomicBool::new(false);
/// Pause demandée par la vidéo (rebuffering)
static PAUSE: AtomicBool = AtomicBool::new(false);
/// Première image vidéo décodée : le son peut démarrer
static VREADY: AtomicBool = AtomicBool::new(false);
/// Première image de la lecture en cours affichée.
pub fn video_ready() -> bool {
    VREADY.load(Relaxed)
}
/// Audio session id de l'AudioTrack HW_AV_SYNC (mode tunneled), 0 = pas encore
static SID: AtomicI32 = AtomicI32::new(0);

/// Vitesse de lecture (bits d'un f32) : l'horloge avance d'autant, le son est étiré sans changer de hauteur.
pub static SPEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);
fn speed() -> f64 {
    f32::from_bits(SPEED.load(Relaxed)) as f64
}

fn set_clock(m: i64, t: i64) {
    *CLOCK.lock().unwrap() = (m, t, true);
    HASCLK.store(true, Relaxed);
}
/// Latence de la sortie son (ns) : d'une reprise à la première trame entendue (~0,12 s sur la TV), corrigée au
/// premier vrai horodatage de chaque reprise.
/// [0] départ (tampon vide : saut, début), [1] reprise après une pause (tampon encore plein, presque immédiate).
static ALAT: [AtomicI64; 2] = [AtomicI64::new(120_000_000), AtomicI64::new(30_000_000)];
/// Horloge provisoire en cours : (temps média µs, instant de la reprise ns, reprise après pause)
static PROV: Mutex<Option<(i64, i64, usize)>> = Mutex::new(None);

/// Reprise du son au temps média `m` (µs) : l'horloge part tout de suite (latence estimée) au lieu d'attendre le
/// premier horodatage ; l'image ne reste plus figée ~1,4 s pendant que le son joue.
fn prov_clock(m: i64, resume: bool) {
    let (t, k) = (now_ns(), resume as usize);
    set_clock(m, t + ALAT[k].load(Relaxed));
    *PROV.lock().unwrap() = Some((m, t, k));
}

/// Vrai horodatage reçu : la latence estimée est corrigée d'après l'écart avec l'horloge provisoire.
fn prov_fix(m: i64, tn: i64) {
    if let Some((pm, pt, k)) = PROV.lock().unwrap().take() {
        let lat = ALAT[k].load(Relaxed);
        let prov_m = pm + ((tn - pt - lat) as f64 / 1000.0 * speed()) as i64;
        let err = m - prov_m;
        // moyenne glissante (un horodatage isolé peut être un peu décalé)
        let (lo, hi) = if k == 1 { (0, 300_000_000) } else { (0, 600_000_000) };
        let new = ((lat - (err as f64 * 1000.0 / speed()) as i64 + lat) / 2).clamp(lo, hi);
        ALAT[k].store(new, Relaxed);
        // instant où la 1re trame (temps pm) a été entendue, d'après ce vrai horodatage
        let heard = tn - ((m - pm) as f64 * 1000.0 / speed()) as i64;
        l!("a latence {} {} ms (écart de l'estimation {} ms, son entendu {} ms après la reprise, horodatage reçu après {} ms)", if k == 1 { "reprise" } else { "départ" }, new / 1_000_000, err / 1000, (heard - pt) / 1_000_000, (now_ns() - pt) / 1_000_000);
    }
}

fn freeze_clock() {
    let mut c = CLOCK.lock().unwrap();
    if c.2 {
        *c = (c.0 + ((now_ns() - c.1) as f64 / 1000.0 * speed()) as i64, 0, false);
    }
}
fn media_now() -> Option<i64> {
    if !HASCLK.load(Relaxed) {
        return None;
    }
    let c = *CLOCK.lock().unwrap();
    Some(if c.2 { c.0 + ((now_ns() - c.1) as f64 / 1000.0 * speed()) as i64 } else { c.0 })
}
fn clock_running() -> bool {
    CLOCK.lock().unwrap().2
}

/// Pause demandée par l'utilisateur (le son en pause fige aussi l'image en mode tunneled).
pub static UPAUSE: AtomicBool = AtomicBool::new(false);
/// Horodatage (µs) du premier échantillon audio écrit, et fréquence : position = pts0 + trames jouées.
static APTS0: AtomicI64 = AtomicI64::new(-1);
static ARATE: AtomicI32 = AtomicI32::new(48000);
/// Position annoncée pendant un redémarrage (recherche) tant que l'audio n'a pas repris.
pub static PENDING_MS: AtomicI64 = AtomicI64::new(-1);
/// position figée à la fin de la vidéo (l'horloge continuerait d'avancer sur la dernière image), -1 sinon
static END_MS: AtomicI64 = AtomicI64::new(-1);
/// Recherche précise : l'audio saute ce qui précède ce point (µs) ; l'image, calée sur le son, suit.
pub static SKIP_US: AtomicI64 = AtomicI64::new(-1);
/// Index de recherche de la lecture en cours : [vidéo, audio] = (fin d'en-tête, (temps µs, octet)…)
pub static IDX: Mutex<[Option<(u64, Vec<(i64, u64)>)>; 2]> = Mutex::new([None, None]);

/// Position de lecture en ms (horloge audio), None avant le démarrage.
pub fn pos_ms() -> Option<i64> {
    if TUN.load(Relaxed) {
        let p0 = APTS0.load(Relaxed);
        if p0 >= 0 {
            let f = jv::apos().max(0);
            return Some(p0 / 1000 + f * 1000 / ARATE.load(Relaxed).max(1) as i64);
        }
    } else if let Some(m) = media_now().filter(|_| HASCLK.load(Relaxed) && clock_set()) {
        let e = END_MS.load(Relaxed);
        return Some(if e >= 0 { (m / 1000).min(e) } else { m / 1000 });
    }
    let p = PENDING_MS.load(Relaxed);
    if p >= 0 { Some(p) } else { None }
}

/// L'horloge a reçu au moins un horodatage de cette lecture.
fn clock_set() -> bool {
    CLOCK.lock().unwrap().0 > 0 || CLOCK.lock().unwrap().2
}

/// Mode tunneled (synchro par la puce) ou synchro par l'appli.
static TUN: AtomicBool = AtomicBool::new(false);

/// « Statistiques pour les geeks » : (codec, largeur, hauteur, images/s, images perdues, tampon vidéo Ko,
/// débit du dernier bloc vidéo Mo/s, mode tunneled)
#[derive(Clone, Default)]
pub struct Stats {
    /// images affichées depuis le début (« dropped of N »)
    pub frames: u64,
    pub mime: String,
    pub w: i32,
    pub h: i32,
    pub fps: f32,
    pub drop: u32,
    pub buf_kb: usize,
    pub dl: f32,
    pub tun: bool,
}
pub static STATS: std::sync::Mutex<Option<Stats>> = std::sync::Mutex::new(None);
/// octets téléchargés (vidéo + son), pour « Network Activity »
pub static DL_BYTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Gain du son (normalisation du volume, f32 en bits) : 1 = inchangé.
pub static GAIN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);
/// Applique le gain à des échantillons 16 bits, sur place (saturation aux bornes).
/// Son coupé (passage SponsorBlock réglé sur « Couper le son »).
pub static MUTE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn apply_gain(b: *mut u8, bytes: i32) {
    if MUTE.load(Relaxed) && !b.is_null() && bytes > 0 {
        unsafe { std::ptr::write_bytes(b, 0, bytes as usize) };
        return;
    }
    let g = f32::from_bits(GAIN.load(Relaxed));
    if (g - 1.0).abs() < 0.01 || b.is_null() || bytes < 2 {
        return;
    }
    let s = unsafe { std::slice::from_raw_parts_mut(b as *mut i16, (bytes / 2) as usize) };
    let gi = (g * 4096.0) as i32;
    for x in s {
        *x = ((*x as i32 * gi) >> 12).clamp(-32768, 32767) as i16;
    }
}
fn stats(f: impl FnOnce(&mut Stats)) {
    f(STATS.lock().unwrap().get_or_insert_default());
}

/// Sauts pour reprendre à `t_us` : (fin d'en-tête, octet du fragment) par flux, None si pas d'index.
/// Début du fragment vidéo (image clé) qui contient `t_us`.
pub fn key_before(t_us: i64) -> Option<i64> {
    let g = IDX.lock().unwrap();
    // index trié par temps : recherche dichotomique
    g[0].as_ref().and_then(|(_, v)| v[..v.partition_point(|x| x.0 <= t_us)].last().map(|x| x.0))
}

/// Image clé (début de fragment vidéo) la plus proche de `t_us`, à `max_us` au plus : une avance rapide qui y
/// tombe repart aussitôt (sinon le décodeur doit décoder toutes les images depuis la clé précédente, jusqu'à
/// plus d'une seconde en AV1).
pub fn key_near(t_us: i64, max_us: i64) -> Option<i64> {
    let g = IDX.lock().unwrap();
    let v = &g[0].as_ref()?.1;
    let i = v.partition_point(|x| x.0 <= t_us);
    [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|k| v.get(k)).map(|x| x.0).filter(|k| (k - t_us).abs() <= max_us).min_by_key(|k| (k - t_us).abs())
}

pub fn jumps(t_us: i64) -> Option<[Option<(u64, u64)>; 2]> {
    let g = IDX.lock().unwrap();
    let f = |i: &Option<(u64, Vec<(i64, u64)>)>| i.as_ref().and_then(|(h, v)| v[..v.partition_point(|x| x.0 <= t_us)].last().or(v.first()).map(|x| (*h, x.1)));
    let (a, b) = (f(&g[0]), f(&g[1]));
    if a.is_none() { None } else { Some([a, b]) }
}

pub fn start(win: usize, v: String, a: Option<String>, tun: bool, jump: [Option<(u64, u64)>; 2]) -> Vec<JoinHandle<()>> {
    note_rate(&v);
    APTS0.store(-1, Relaxed);
    END_MS.store(-1, Relaxed);
    UPAUSE.store(false, Relaxed);
    let tun = tun && a.is_some();
    TUN.store(tun, Relaxed);
    SID.store(0, Relaxed);
    *CLOCK.lock().unwrap() = (0, 0, false);
    *SEQ0.lock().unwrap() = None;
    *HEAD.lock().unwrap() = (0, -1, 0);
    LIVE.store(v.contains("&live=1"), Relaxed);
    HASCLK.store(false, Relaxed);
    PAUSE.store(false, Relaxed);
    VREADY.store(false, Relaxed);
    let mut h = Vec::new();
    let vp = Arc::new(Pipe::new());
    PIPES.lock().unwrap()[0] = Some(vp.clone());
    let mp4 = net::param(&v, "mime").is_some_and(|m| m.contains("mp4"));
    let pre = if jump[0].is_none() { take_pre(&v) } else { None };
    if pre.is_some() {
        l!("début des flux déjà préchargé");
    }
    let (pv, pa) = pre.map_or((None, None), |(a, b)| (Some(a), Some(b)));
    {
        let vp = vp.clone();
        h.push(spawn("dl-v", move || dl_pre(v, vp, 40 << 20, "v", jump[0], pv)));
    }
    let au = a.is_some();
    if let Some(a) = a {
        let amp4 = net::param(&a, "mime").is_some_and(|m| m.contains("mp4"));
        let ap = Arc::new(Pipe::new());
        PIPES.lock().unwrap()[1] = Some(ap.clone());
        let ap2 = ap.clone();
        h.push(spawn("dl-a", move || dl_pre(a, ap2, 2 << 20, "a", jump[1], pa)));
        h.push(spawn("adec", move || {
            if (if tun { audio_t(ap, amp4) } else { audio(ap, amp4) }).is_none() {
                l!("a: fin/erreur");
            }
        }));
    }
    h.push(spawn("vdec", move || {
        if (if tun { video_t(vp, win, mp4) } else { video(vp, win, mp4, au) }).is_none() {
            l!("v: fin/erreur");
        }
        unsafe { ANativeWindow_release(win as *mut ANativeWindow) };
    }));
    h
}

fn strip_range(p: &str) -> String {
    p.split('&').filter(|kv| !kv.starts_with("range=")).collect::<Vec<_>>().join("&")
}

/// État partagé des téléchargeurs parallèles d'un même flux.
struct Sh {
    /// prochain octet à pousser dans le tuyau (réassemblage dans l'ordre)
    pushed: Mutex<u64>,
    cv: Condvar,
    /// (prochain octet à attribuer, taille du prochain bloc)
    next: Mutex<(u64, u64)>,
    dead: AtomicBool,
    /// fin réelle du fichier si découverte en cours de route (taille absente de l'URL)
    eof: std::sync::atomic::AtomicU64,
    /// recherche : (fin d'en-tête, octet de reprise)
    jump: Option<(u64, u64)>,
}

impl Sh {
    /// L'en-tête est entièrement poussé : la suite du tuyau reprend à l'octet de reprise.
    fn jumped(&self, g: &mut u64) {
        if let Some((h, o)) = self.jump {
            if *g == h {
                *g = o;
            }
        }
    }
}

/// Bloc en cours : ce qui est téléchargé mais pas encore poussé.
struct Blk {
    got: u64,
    flushed: u64,
    acc: Vec<u8>,
}

impl Blk {
    fn put(&mut self, d: &[u8], sh: &Sh, p: &Pipe) {
        self.got += d.len() as u64;
        let mut g = sh.pushed.lock().unwrap();
        if *g == self.flushed {
            // ce bloc est en tête : on diffuse directement
            if !self.acc.is_empty() {
                p.push(&self.acc);
                self.flushed += self.acc.len() as u64;
                self.acc.clear();
            }
            p.push(d);
            self.flushed += d.len() as u64;
            *g = self.flushed;
            sh.jumped(&mut g);
            drop(g);
            sh.cv.notify_all();
        } else {
            self.acc.extend_from_slice(d);
        }
    }
    fn finish(&mut self, sh: &Sh, p: &Pipe) -> bool {
        if self.acc.is_empty() {
            // tout a déjà été diffusé en tête (et le compteur a pu sauter au fragment visé par une recherche)
            return true;
        }
        let mut g = sh.pushed.lock().unwrap();
        while *g != self.flushed {
            if self.acc.is_empty() && self.flushed >= sh.eof.load(Relaxed) {
                return true; // bloc entièrement au-delà de la fin du fichier
            }
            if p.dead() || sh.dead.load(Relaxed) {
                return false;
            }
            g = sh.cv.wait_timeout(g, Duration::from_millis(100)).unwrap().0;
        }
        p.push(&self.acc);
        self.flushed += self.acc.len() as u64;
        self.acc = Vec::new();
        *g = self.flushed;
        sh.jumped(&mut g);
        drop(g);
        sh.cv.notify_all();
        true
    }
}

/// Une requête de plage. Ok(Some(loc)) = redirection.
fn range(c: &mut Option<net::Conn>, host: &str, path: &str, b: &mut Blk, end: u64, tmp: &mut [u8], sh: &Sh, p: &Pipe, max: usize) -> io::Result<Option<String>> {
    if c.as_ref().is_none_or(|c| c.host != host) {
        *c = Some(match net::pool_take(host) {
            Some(x) => x,
            None => net::Conn::open(host)?,
        });
    }
    let cc = c.as_mut().unwrap();
    let r = cc.get(&format!("{path}&range={}-{end}", b.got))?;
    if (300..400).contains(&r.status) {
        *c = None;
        return Ok(Some(r.loc.unwrap_or_default()));
    }
    if r.status == 416 {
        // au-delà de la fin (taille du fichier inconnue) : on termine ce bloc et tout le flux
        sh.eof.fetch_min(b.got, Relaxed);
        b.got = end + 1;
        return Ok(None);
    }
    if r.status != 200 && r.status != 206 {
        *c = None;
        return Err(io::Error::other(format!("http {}", r.status)));
    }
    let n = r.len.ok_or_else(|| io::Error::other("pas de content-length"))?;
    if n < end + 1 - b.got {
        // fichier plus court que la plage demandée : c'est la fin
        sh.eof.fetch_min(b.got + n, Relaxed);
    }
    let mut left = n;
    let t0 = now_ns();
    while left > 0 {
        if p.dead() {
            return Ok(None);
        }
        let w = left.min(tmp.len() as u64) as usize;
        let k = match cc.body(&mut tmp[..w]) {
            Ok(k) => k,
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => 0,
            Err(e) => return Err(e),
        };
        b.put(&tmp[..k], sh, p);
        left -= k as u64;
        // connexion bridée alors que le tampon est bas : on la jette, la suivante repart de b.got
        let dt = now_ns() - t0;
        if left > 64 << 10 && dt > 400_000_000 && ((n - left) as i64) * 1000 < dt && p.len() < max / 2 {
            *c = None;
            return Err(io::Error::new(io::ErrorKind::Interrupted, format!("lent ({} Ko en {} ms)", (n - left) >> 10, dt / 1_000_000)));
        }
    }
    if b.got < end + 1 && b.got >= sh.eof.load(Relaxed) {
        b.got = end + 1;
    }
    Ok(None)
}

fn worker(url: Arc<String>, total: u64, p: Arc<Pipe>, sh: Arc<Sh>, max: usize, tag: String) {
    let mut cur = url.to_string();
    let (mut host0, mut path0) = net::split(&cur);
    let mut c: Option<net::Conn> = None;
    let mut tmp = vec![0u8; 1 << 16];
    let mut fails = 0;
    // refus 403 d'affilée au milieu du fichier, et adresses neuves déjà demandées
    let (mut f403, mut renewed) = (0u32, 0u32);
    // fin de fichier refusée : adresse renouvelée une fois avant de croire à une limite de YouTube
    let mut end_renew = false;
    while !p.dead() && !sh.dead.load(Relaxed) {
        if !p.wait_room(max) {
            break;
        }
        let (off, end) = {
            let mut g = sh.next.lock().unwrap();
            // recherche : après l'en-tête on saute directement au fragment visé
            let mut lim = total;
            if let Some((h, o)) = sh.jump {
                if g.0 >= h && g.0 < o {
                    g.0 = o;
                }
                if g.0 < h {
                    lim = h;
                }
            }
            if g.0 >= total.min(sh.eof.load(Relaxed)) {
                break;
            }
            let (o, e) = (g.0, (g.0 + g.1).min(lim) - 1);
            g.0 = e + 1;
            g.1 = (g.1 * 2).min(4 << 20);
            (o, e)
        };
        let mut b = Blk { got: off, flushed: off, acc: Vec::new() };
        // redirection valable pour CE bloc uniquement : le nœud d'origine reste le principal
        let mut rd: Option<(String, String)> = None;
        let mut rc: Option<net::Conn> = None;
        let t0 = now_ns();
        // fin de fichier refusée (403) : plage demandée raccourcie de moitié jusqu'à passer
        let mut cap: Option<u64> = None;
        while b.got <= end && !p.dead() && !sh.dead.load(Relaxed) {
            let e2 = cap.filter(|&x| x >= b.got).unwrap_or(end);
            let res = match &rd {
                None => range(&mut c, &host0, &path0, &mut b, e2, &mut tmp, &sh, &p, max),
                Some((h, pp)) => range(&mut rc, h, pp, &mut b, e2, &mut tmp, &sh, &p, max),
            };
            match res {
                Ok(None) => {
                    if off == 0 {
                        l!("{tag} premiers octets {} ms", ms());
                    }
                    fails = 0;
                    f403 = 0;
                }
                Ok(Some(loc)) => {
                    let (h, pp) = net::split(&loc);
                    l!("{tag} bloc {off} redirigé vers {h}");
                    rd = Some((h, strip_range(&pp)));
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                    l!("{tag} connexion {e}, on en ouvre une autre");
                    rd = None;
                }
                // YouTube (nov. 2026, sans jeton PO) ne sert que la ~1re minute d'un fichier : le bloc final d'un
                // Short un peu plus long échouait en entier (Short sans le son). On redemande moins loin, par
                // moitiés ; quand même 2 Ko sont refusés, le flux s'arrête là (le Short finit à la limite).
                Err(e) if b.got > 0 && e.to_string() == "http 403" && end + 1 >= total.min(sh.eof.load(Relaxed)) => {
                    c = None;
                    rc = None;
                    rd = None;
                    // adresse expirée pile sur le dernier bloc (le plus souvent) : renouvelée d'abord, sinon la fin
                    // de la vidéo était coupée et la suivante démarrait en avance
                    if !std::mem::replace(&mut end_renew, true) {
                        if let Some(nu) = net::refresh_url(&cur) {
                            l!("{tag} fin du fichier refusée à {} : adresses neuves", b.got);
                            crate::cur_renew(&cur, &nu);
                            cur = nu;
                            (host0, path0) = net::split(&cur);
                            continue;
                        }
                    }
                    if e2 - b.got < 2 << 10 {
                        l!("{tag} fin du fichier refusée à {} (sur {total}) : le flux s'arrête là", b.got);
                        sh.eof.fetch_min(b.got, Relaxed);
                        b.got = end + 1;
                    } else {
                        cap = Some(b.got + (e2 - b.got) / 2);
                    }
                }
                Err(e) => {
                    l!("{tag} erreur {e} à {}", b.got);
                    c = None;
                    rc = None;
                    rd = None;
                    // adresses refusées (expirées, ou retirées par YouTube) : deux 403 d'affilée → adresses neuves
                    // demandées au serveur pour le même format, et reprise au même octet (2 fois au plus)
                    if e.to_string() == "http 403" {
                        f403 += 1;
                        if f403 >= 2 && renewed < 3 {
                            renewed += 1;
                            f403 = 0;
                            match net::refresh_url(&cur) {
                                Some(nu) => {
                                    l!("{tag} 403 à répétition à {} : adresses neuves, reprise au même endroit", b.got);
                                    crate::cur_renew(&cur, &nu);
                                    cur = nu;
                                    (host0, path0) = net::split(&cur);
                                    fails = 0;
                                    continue;
                                }
                                None => l!("{tag} 403 : pas d'adresse neuve pour ce format"),
                            }
                        }
                    }
                    fails += 1;
                    // ~5 s de tentatives espacées (Wi-Fi coupé un instant) ; au-delà, la lecture est relancée (dl_from)
                    if fails > 8 {
                        sh.dead.store(true, Relaxed);
                        break;
                    }
                    sleep(Duration::from_millis((100 * fails as u64).min(1000)));
                }
            }
        }
        let n = end + 1 - off;
        DL_BYTES.fetch_add(n, Relaxed);
        if n >= 1 << 20 {
            if tag.starts_with('v') {
                let r = n as f32 * 1e3 / (now_ns() - t0).max(1) as f32;
                stats(|x| x.dl = r);
            }
            l!("{tag} bloc {} Ko à {:.1} Mo/s{}", n >> 10, n as f64 * 1e3 / (now_ns() - t0).max(1) as f64, if rd.is_some() { " (redirigé)" } else { "" });
        }
        if !b.finish(&sh, &p) {
            break;
        }
    }
    // fin normale (fichier entier, réponse lue jusqu'au bout) : connexion rendue à la réserve, pour une avance / recul
    // (sinon, coupée en plein bloc par un saut, elle n'est plus réutilisable)
    if !p.dead() && !sh.dead.load(Relaxed) {
        if let Some(c) = c {
            net::pool_put(c);
        }
    }
}

/// Lecture en cours : connexions ouvertes d'avance vers les serveurs des flux (2 vidéo, 1 son), renouvelées avant
/// d'être trop vieilles ; une avance / recul en prend une au lieu d'ouvrir une connexion TLS (30 à 200 ms).
static KEEP_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn keep_conns(v: &str, a: &str) {
    let id = KEEP_ID.fetch_add(1, Relaxed) + 1;
    if v.contains("&live=1") {
        return;
    }
    let (hv, ha) = (net::split(v).0, net::split(a).0);
    std::thread::spawn(move || {
        // pas pendant le démarrage (les téléchargements ouvrent déjà les leurs)
        sleep(Duration::from_secs(3));
        while !STOP.load(Relaxed) && KEEP_ID.load(Relaxed) == id {
            for (h, n) in [(&hv, 2), (&ha, 1)] {
                // fraîche encore au moins 4 s (le prochain passage)
                for _ in net::pool_fresh(h, Duration::from_secs(4))..n {
                    match net::Conn::open(h) {
                        Ok(c) if !STOP.load(Relaxed) && KEEP_ID.load(Relaxed) == id => net::pool_put(c),
                        _ => break,
                    }
                }
            }
            sleep(Duration::from_secs(3));
        }
    });
}

/// Direct : premier segment commun à la vidéo et à l'audio (pour qu'elles restent synchrones).
static SEQ0: Mutex<Option<u64>> = Mutex::new(None);
/// Lecture d'un direct (segments) : seuils de tampon réduits.
static LIVE: AtomicBool = AtomicBool::new(false);
/// Direct : (dernier segment, son heure média en ms, instant de sa découverte en ns).
static HEAD: Mutex<(u64, i64, i64)> = Mutex::new((0, -1, 0));

fn note_head(seq: Option<u64>, t: Option<i64>) {
    if let (Some(s), Some(t)) = (seq, t) {
        let mut g = HEAD.lock().unwrap();
        if s > g.0 || g.1 < 0 {
            *g = (s, t, now_ns());
        }
    }
}

/// Heure média du bord du direct maintenant (ms), d'après le dernier segment annoncé.
pub fn live_edge_ms() -> Option<i64> {
    let g = *HEAD.lock().unwrap();
    if g.1 < 0 { None } else { Some(g.1 + (now_ns() - g.2) / 1_000_000) }
}

/// Segment qui contient l'heure média `t_ms` (le segment N commence ≈ (tête - N) segments avant la tête).
pub fn live_seq(t_ms: i64, seg_ms: i64) -> u64 {
    let (s, h, _) = *HEAD.lock().unwrap();
    let back = ((h - t_ms).max(0) + seg_ms - 1) / seg_ms.max(1);
    s.saturating_sub(back as u64)
}

/// Saut dans un direct : au segment `seq`, ou au bord du direct (None).
pub fn seek_live(v: String, a: String, seq: Option<u64>, t_us: i64) -> Vec<JoinHandle<()>> {
    *SEQ0.lock().unwrap() = seq;
    seek_inplace(v, a, t_us, [None, None])
}

/// Avant-dernier segment du direct (≈ 5-10 s de retard, démarrage immédiat), via une requête HEAD.
fn first_seq(c: &mut Option<net::Conn>, host: &str, path: &str) -> u64 {
    let mut g = SEQ0.lock().unwrap();
    if let Some(s) = *g {
        return s;
    }
    let (mut host, mut path, mut head) = (host.to_owned(), format!("{path}&sq=0"), None);
    for _ in 0..4 {
        if c.as_ref().is_none_or(|x| x.host != host) {
            *c = net::Conn::open(&host).ok();
        }
        let Some(cc) = c.as_mut() else { break };
        match cc.req("HEAD", &path) {
            Ok(r) if r.head.is_some() => {
                head = r.head;
                note_head(r.head, r.head_ms);
                break;
            }
            Ok(r) => match r.loc {
                Some(loc) => {
                    (host, path) = net::split(&loc);
                    *c = None;
                }
                None => break,
            },
            Err(_) => *c = None,
        }
    }
    let s = head.map(|h| h.saturating_sub(1)).unwrap_or(0);
    l!("direct : dernier segment {head:?}, départ au segment {s} ({} ms)", ms());
    *g = Some(s);
    s
}

enum Seg {
    Ok,
    Missing,
    Fail(String),
}

/// Télécharge le segment `seq` vers le tuyau. `done` = octets déjà poussés lors d'un essai précédent (on les saute).
fn seg_once(c: &mut Option<net::Conn>, host0: &str, path0: &str, seq: u64, done: &mut u64, head: &mut u64, p: &Pipe, tmp: &mut [u8]) -> Seg {
    let (mut host, mut path) = (host0.to_owned(), format!("{path0}&sq={seq}"));
    for _ in 0..4 {
        if c.as_ref().is_none_or(|x| x.host != host) {
            match net::Conn::open(&host) {
                Ok(x) => *c = Some(x),
                Err(e) => return Seg::Fail(format!("connexion {e}")),
            }
        }
        let cc = c.as_mut().unwrap();
        // hang=1 : googlevideo garde la requête ouverte jusqu'à ce que le segment existe (parfois > 5 s)
        cc.wait = 100;
        let r = match cc.get(&path) {
            Ok(r) => r,
            Err(e) => {
                *c = None;
                return Seg::Fail(format!("en-têtes {e}"));
            }
        };
        if let Some(h) = r.head {
            *head = h;
            note_head(r.head, r.head_ms);
        }
        if (300..400).contains(&r.status) {
            // redirection valable pour ce segment uniquement
            let Some(loc) = r.loc else { return Seg::Fail("redirection sans adresse".into()) };
            (host, path) = net::split(&loc);
            *c = None;
            continue;
        }
        if r.status != 200 {
            if r.len.is_none_or(|n| cc.drain(n).is_err()) {
                *c = None;
            }
            return if matches!(r.status, 204 | 404 | 410) { Seg::Missing } else { Seg::Fail(format!("http {}", r.status)) };
        }
        // corps à taille connue, ou « chunked » au bord du direct (segment envoyé pendant sa production)
        let mut off = 0u64;
        let mut read = |cc: &mut net::Conn, n: u64, off: &mut u64| -> Result<(), String> {
            let end = *off + n;
            while *off < end {
                if p.dead() {
                    return Err("arrêt".into());
                }
                let w = (end - *off).min(tmp.len() as u64) as usize;
                let k = match cc.body(&mut tmp[..w]) {
                    Ok(k) => k,
                    Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => 0,
                    Err(e) => return Err(format!("corps {e} à {}", *off)),
                };
                // ne pousser que ce qui ne l'a pas déjà été (reprise après coupure)
                let a = (*done).saturating_sub(*off).min(k as u64) as usize;
                if a < k {
                    p.push(&tmp[a..k]);
                    *done += (k - a) as u64;
                }
                *off += k as u64;
            }
            Ok(())
        };
        let r2 = match (r.len, r.chunked) {
            (Some(n), false) => read(cc, n, &mut off),
            (_, true) => loop {
                match cc.chunk() {
                    Ok(0) => break Ok(()),
                    Ok(n) => {
                        if let Err(e) = read(cc, n, &mut off) {
                            break Err(e);
                        }
                    }
                    Err(e) => break Err(format!("morceau {e}")),
                }
            },
            (None, false) => Err("ni taille ni chunked".into()),
        };
        return match r2 {
            Ok(()) => Seg::Ok,
            Err(e) => {
                *c = None;
                Seg::Fail(e)
            }
        };
    }
    Seg::Fail("trop de redirections".into())
}

/// Direct / rediffusion : segments numérotés `&sq=N` (chacun autonome : ftyp+moov+moof+mdat).
/// Direct : on part de l'avant-dernier segment ; `hang=1` fait attendre googlevideo au bord du direct.
fn dl_seg(url: String, p: Arc<Pipe>, tag: &'static str) {
    let live = url.ends_with("#L");
    let (host0, path0) = net::split(url.trim_end_matches("#L"));
    let mut c: Option<net::Conn> = None;
    let mut seq = if live { first_seq(&mut c, &host0, &path0) } else { 0 };
    let (mut tmp, mut fails, mut head) = (vec![0u8; 1 << 16], 0, u64::MAX);
    // direct : adresses expirées (direct regardé plus de 6 h, ou lancé depuis une vieille résolution) → refus 403
    // sans fin (« en direct on n'abandonne jamais ») ; au 3e d'affilée, la lecture est relancée avec des neuves
    let mut n403 = 0u32;
    let mut note = |e: &str, p: &Arc<Pipe>| {
        n403 = if e == "http 403" { n403 + 1 } else { 0 };
        if n403 == 3 && is_current(p) {
            crate::recover(&format!("{tag} direct refusé (403 à répétition)"));
        }
    };
    l!("{tag} {} à partir du segment {seq}", if live { "direct" } else { "rediffusion" });
    while !p.dead() && p.wait_room(48 << 20) {
        if !live && seq > head {
            l!("{tag} fin de la rediffusion (segment {head})");
            break;
        }
        let mut done = 0u64;
        let t = now_ns();
        match seg_once(&mut c, &host0, &path0, seq, &mut done, &mut head, &p, &mut tmp) {
            Seg::Ok => {
                if seq % 12 == 0 || done >= 1 << 20 && (now_ns() - t) > 2_000_000_000 {
                    l!("{tag} segment {seq} : {} Ko en {} ms (tête {head})", done >> 10, (now_ns() - t) / 1_000_000);
                }
                seq += 1;
                fails = 0;
            }
            Seg::Missing if !live => {
                l!("{tag} fin de la rediffusion au segment {seq}");
                break;
            }
            // segment sorti de la fenêtre de retour en arrière : on rejoint le bord du direct
            Seg::Missing if head != u64::MAX && seq + 3 < head => {
                l!("{tag} segment {seq} hors de la fenêtre du direct (tête {head}) : retour au bord");
                seq = head - 1;
            }
            Seg::Missing => sleep(Duration::from_millis(500)),
            Seg::Fail(e) => {
                fails += 1;
                l!("{tag} segment {seq} : {e} (essai {fails})");
                note(&e, &p);
                if !live && fails > 10 {
                    l!("{tag} abandon au segment {seq}");
                    // pas la fin de la rediffusion : relance (tuyau laissé ouvert, sinon « vidéo finie »)
                    if is_current(&p) {
                        crate::recover("rediffusion abandonnée");
                        return;
                    }
                    break;
                }
                // reprise du même segment (octets déjà poussés sautés), de plus en plus espacée ; en direct on n'abandonne jamais
                loop {
                    if p.dead() {
                        break;
                    }
                    sleep(Duration::from_millis((150 * fails as u64).min(2000)));
                    match seg_once(&mut c, &host0, &path0, seq, &mut done, &mut head, &p, &mut tmp) {
                        Seg::Ok => {
                            seq += 1;
                            fails = 0;
                            break;
                        }
                        Seg::Missing => break,
                        Seg::Fail(e) => {
                            fails += 1;
                            l!("{tag} segment {seq} : {e} (essai {fails})");
                            note(&e, &p);
                            if !live && fails > 10 {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    p.end();
}

/// Comme dl, mais en poussant d'abord le début déjà préchargé.
fn dl_pre(url: String, p: Arc<Pipe>, max: usize, tag: &'static str, jump: Option<(u64, u64)>, pre: Option<Arc<Vec<u8>>>) {
    match pre {
        Some(b) if jump.is_none() && !url.contains("&live=1") => {
            p.push(&b);
            dl_from(url, p, max, tag, None, b.len() as u64);
        }
        _ => dl(url, p, max, tag, jump),
    }
}

fn dl(url: String, p: Arc<Pipe>, max: usize, tag: &'static str, jump: Option<(u64, u64)>) {
    dl_from(url, p, max, tag, jump, 0);
}

fn dl_from(url: String, p: Arc<Pipe>, max: usize, tag: &'static str, jump: Option<(u64, u64)>, start: u64) {
    if url.contains("&live=1") {
        return dl_seg(url, p, tag);
    }
    let total: u64 = net::param(&url, "clen").and_then(|s| s.parse().ok()).unwrap_or(u64::MAX);
    let sh = Arc::new(Sh { pushed: Mutex::new(start), cv: Condvar::new(), next: Mutex::new((start, if start > 0 { 1 << 20 } else { 256 << 10 })), dead: AtomicBool::new(false), eof: std::sync::atomic::AtomicU64::new(u64::MAX), jump });
    let url = Arc::new(url);
    let nw = if tag == "v" { 2 } else { 1 };
    let hs: Vec<_> = (0..nw)
        .map(|i| {
            let (u, p, sh) = (url.clone(), p.clone(), sh.clone());
            let t = format!("{tag}{i}");
            spawn(&format!("dl-{t}"), move || worker(u, total, p, sh, max, t))
        })
        .collect();
    for h in hs {
        let _ = h.join();
    }
    // flux abandonné (erreurs à répétition) : ce n'est PAS la fin de la vidéo (avant : fin du tuyau → « vidéo finie »,
    // la suivante démarrait ; ou son coupé, image figée). Lecture relancée par l'interface, tuyau laissé ouvert.
    if sh.dead.load(Relaxed) && !p.dead() && is_current(&p) {
        crate::recover(&format!("{tag} flux abandonné à {} Mo", *sh.pushed.lock().unwrap() >> 20));
        return;
    }
    l!("{tag} téléchargement fini {} Mo", *sh.pushed.lock().unwrap() >> 20);
    p.end();
}

/// Tuyau de la lecture en cours (pas celui d'une lecture ou d'un saut déjà remplacés).
fn is_current(p: &Arc<Pipe>) -> bool {
    PIPES.lock().unwrap().iter().flatten().any(|x| Arc::ptr_eq(x, p))
}

enum Dm {
    W(Webm),
    M(Mp4),
}
impl Dm {
    fn next(&mut self, s: &mut Src) -> Option<Frame> {
        match self {
            Dm::W(w) => w.next(s),
            Dm::M(m) => m.next(s),
        }
    }
}

unsafe fn codec(mime: &str, w: i32, h: i32, csd: &[&[u8]], audio: (i32, i32), win: *mut ANativeWindow, sid: i32, col: i32) -> Option<*mut AMediaCodec> {
    unsafe {
        let mc = CString::new(mime).unwrap();
        let t0 = now_ns();
        // décodeur vidéo créé d'avance pendant l'aperçu (seulement créé : configuré ici, sur la vraie surface)
        let pre = if w > 0 && !win.is_null() { take_created(mime, w, h) } else { None };
        let was_pre = pre.is_some();
        let c = pre.unwrap_or_else(|| AMediaCodec_createDecoderByType(mc.as_ptr()));
        if c.is_null() {
            l!("pas de décodeur pour {mime}");
            return None;
        }
        let mut nm = null_mut();
        // nom du décodeur (journal) : Android 9 et plus
        let a = crate::ffi::api28();
        if let (Some(get), Some(rel)) = (a.codec_get_name, a.codec_release_name) {
            if get(c, &mut nm) == 0 {
                l!("décodeur {mime} = {} ({} ms)", CStr::from_ptr(nm).to_string_lossy(), ms());
                rel(c, nm);
            }
        }
        let f = AMediaFormat_new();
        AMediaFormat_setString(f, c"mime".as_ptr(), mc.as_ptr());
        if w > 0 {
            AMediaFormat_setInt32(f, c"width".as_ptr(), w);
            AMediaFormat_setInt32(f, c"height".as_ptr(), h);
            AMediaFormat_setInt32(f, c"max-input-size".as_ptr(), 4 << 20);
            if col > 0 {
                // BT.2020, PQ (ST 2084) ou HLG, plage limitée : le plan vidéo passe en HDR
                AMediaFormat_setInt32(f, c"color-standard".as_ptr(), 6);
                AMediaFormat_setInt32(f, c"color-transfer".as_ptr(), if col == 2 { 7 } else { 6 });
                AMediaFormat_setInt32(f, c"color-range".as_ptr(), 2);
            }
        } else {
            AMediaFormat_setInt32(f, c"sample-rate".as_ptr(), audio.0);
            AMediaFormat_setInt32(f, c"channel-count".as_ptr(), audio.1);
        }
        if sid > 0 {
            AMediaFormat_setInt32(f, c"feature-tunneled-playback".as_ptr(), 1);
            AMediaFormat_setInt32(f, c"audio-session-id".as_ptr(), sid);
        }
        for (i, d) in csd.iter().enumerate() {
            let k = CString::new(format!("csd-{i}")).unwrap();
            AMediaFormat_setBuffer(f, k.as_ptr(), d.as_ptr() as _, d.len());
        }
        let t1 = now_ns();
        let r = AMediaCodec_configure(c, f, win, null_mut(), 0);
        AMediaFormat_delete(f);
        let t2 = now_ns();
        let st = if r == 0 { AMediaCodec_start(c) } else { 0 };
        if w > 0 {
            l!("décodeur {mime} {w}x{h} : création {} ms{}, configuration {} ms, démarrage {} ms", (t1 - t0) / 1_000_000, if was_pre { " (créé d'avance)" } else { "" }, (t2 - t1) / 1_000_000, (now_ns() - t2) / 1_000_000);
        }
        if r != 0 || st != 0 {
            l!("configure/start {mime} échoue {r}");
            AMediaCodec_delete(c);
            return None;
        }
        Some(c)
    }
}

/// Remplit les tampons d'entrée libres. Renvoie false à la fin du flux.
unsafe fn feed(c: *mut AMediaCodec, dm: &mut Dm, s: &mut Src) -> bool {
    unsafe { feed_from(c, dm, s, i64::MIN) }
}

/// Comme `feed`, mais les trames avant `skip_before` (µs) sont sautées sans être décodées (son : chaque trame se
/// décode seule ; après une recherche, le fragment pouvait faire décoder puis jeter une vingtaine de secondes).
unsafe fn feed_from(c: *mut AMediaCodec, dm: &mut Dm, s: &mut Src, skip_before: i64) -> bool {
    unsafe {
        loop {
            let i = AMediaCodec_dequeueInputBuffer(c, 0);
            if i < 0 {
                return true;
            }
            let i = i as usize;
            let next = loop {
                let Some(f) = dm.next(s) else { break None };
                if f.pts >= skip_before {
                    break Some(f);
                }
                if s.skip(f.size as u64).is_none() {
                    break None;
                }
            };
            let Some(f) = next else {
                if s.p.dead() && !STOP.load(Relaxed) {
                    return true; // saut en cours : le tampon d'entrée sera rendu par le flush
                }
                AMediaCodec_queueInputBuffer(c, i, 0, 0, 0, 4);
                return false;
            };
            let mut cap = 0usize;
            let b = AMediaCodec_getInputBuffer(c, i, &mut cap);
            if f.size > cap {
                l!("trame trop grosse {} > {cap}", f.size);
                if s.skip(f.size as u64).is_none() {
                    return false;
                }
                AMediaCodec_queueInputBuffer(c, i, 0, 0, f.pts as u64, 0);
                continue;
            }
            let d = std::slice::from_raw_parts_mut(b, f.size);
            if s.fill(d).is_none() {
                if s.p.dead() && !STOP.load(Relaxed) {
                    return true;
                }
                AMediaCodec_queueInputBuffer(c, i, 0, 0, 0, 4);
                return false;
            }
            if let Dm::M(m) = dm {
                m.annexb(d);
            }
            AMediaCodec_queueInputBuffer(c, i, 0, f.size, f.pts as u64, if f.key { 1 } else { 0 });
        }
    }
}

fn vopen(p: &Arc<Pipe>, mp4: bool) -> Option<(Src, Dm, &'static str, i32, i32, Vec<Vec<u8>>)> {
    let mut s = Src::new(p.clone());
    let (dm, mime, w, h, csd) = if mp4 {
        let m = Mp4::open(&mut s)?;
        let (mime, w, h, csd) = (m.mime, m.w, m.h, m.csd.clone());
        if !m.idx.is_empty() {
            IDX.lock().unwrap()[0] = Some((m.hdr_end, m.idx.clone()));
            l!("v index : {} entrées, en-tête {} o", m.idx.len(), m.hdr_end);
        }
        (Dm::M(m), mime, w, h, csd)
    } else {
        let mut wb = Webm::open(&mut s)?;
        let t = wb.tracks.iter().find(|t| t.codec.starts_with("V_"))?;
        let mime = match t.codec.as_str() {
            "V_VP9" => "video/x-vnd.on2.vp9",
            "V_AV1" => "video/av01",
            "V_VP8" => "video/x-vnd.on2.vp8",
            c => {
                l!("codec webm inconnu {c}");
                return None;
            }
        };
        let (n, w, h, csd) = (t.num, t.w, t.h, if mime == "video/av01" { vec![t.private.clone()] } else { vec![] });
        wb.want = n;
        if !wb.idx.is_empty() {
            IDX.lock().unwrap()[0] = Some((wb.hdr_end, wb.idx.clone()));
            l!("v index : {} entrées, en-tête {} o", wb.idx.len(), wb.hdr_end);
        }
        (Dm::W(wb), mime, w, h, csd)
    };
    Some((s, dm, mime, w, h, csd))
}

/// Décodeur vidéo préparé d'avance (focus sur une miniature) : (mime, largeur, hauteur, décodeur, lecteur d'images
/// factice sur lequel il est branché). Il ne prend pas la surface vidéo : l'aperçu (qui l'occupe) ne le détruit plus,
/// et au clic il y est rebranché (setOutputSurface) au lieu d'être créé (~200 ms en AV1 4K).
/// Décodeur vidéo seulement créé (ni configuré ni démarré) pendant l'aperçu : (type, décodeur).
/// Gardé pour la vidéo prévue (taille) : l'aperçu, plus petit, ne le prend pas.
static CREATED: Mutex<Option<(String, i32, i32, usize)>> = Mutex::new(None);

fn take_created(mime: &str, w: i32, h: i32) -> Option<*mut AMediaCodec> {
    let mut g = CREATED.lock().unwrap();
    if g.as_ref().is_some_and(|x| x.0 == mime && x.1 == w && x.2 == h) {
        return g.take().map(|x| x.3 as *mut AMediaCodec);
    }
    None
}

/// Crée d'avance le décodeur du type `mime` (la création du composant ne touche pas à la surface ni aux tampons :
/// sans le défaut du décodeur démarré sur une surface factice puis rebranché).
fn pre_create(mime: &str, w: i32, h: i32) {
    let mut g = CREATED.lock().unwrap();
    if let Some(x) = g.as_mut().filter(|x| x.0 == mime) {
        (x.1, x.2) = (w, h);
        return;
    }
    if let Some((.., c)) = g.take() {
        std::thread::spawn(move || unsafe { AMediaCodec_delete(c as _) });
    }
    let mc = CString::new(mime).unwrap();
    let t = now_ns();
    let c = unsafe { AMediaCodec_createDecoderByType(mc.as_ptr()) };
    if !c.is_null() {
        l!("décodeur {mime} créé d'avance en {} ms", (now_ns() - t) / 1_000_000);
        *g = Some((mime.to_owned(), w, h, c as usize));
    }
}

static WARM: Mutex<Option<(String, i32, i32, usize, usize)>> = Mutex::new(None);
/// HDR de la vidéo à lire (0 SDR, 1 PQ, 2 HLG) : transmis au décodeur, qui bascule l'écran en HDR.
pub static VCOLOR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
/// Débuts de flux préchargés : (url vidéo, octets vidéo, octets audio), les plus récents à la fin.
static PRE: Mutex<Vec<(String, Arc<Vec<u8>>, Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
const PRE_V: u64 = 1 << 20;
const PRE_A: u64 = 64 << 10;

/// Lecteur d'images factice (surface jamais lue) : (lecteur, sa surface). `max` images : le décodeur prévoit d'après
/// elle le nombre de tampons retenus par la surface ; 2 (il en retient 3) couvre la surface vidéo (2), qu'il rejoindra.
fn reader(max: i32) -> Option<(usize, usize)> {
    unsafe {
        let mut r = null_mut();
        // AIMAGE_FORMAT_PRIVATE (format interne du décodeur), usage GPU_SAMPLED_IMAGE (exigé avec PRIVATE)
        let e = AImageReader_newWithUsage(16, 16, 0x22, 0x100, max, &mut r);
        if e != 0 || r.is_null() {
            l!("surface factice : AImageReader_newWithUsage {e}");
            return None;
        }
        let mut w = null_mut();
        if AImageReader_getWindow(r, &mut w) != 0 || w.is_null() {
            AImageReader_delete(r);
            return None;
        }
        Some((r as usize, w as usize))
    }
}

/// Fermeture d'un décodeur préparé et de son lecteur factice (en arrière-plan : ~150 ms en AV1).
fn free_warm(c: usize, r: usize) {
    std::thread::spawn(move || unsafe {
        AMediaCodec_stop(c as _);
        AMediaCodec_delete(c as _);
        if r != 0 {
            AImageReader_delete(r as _);
        }
    });
}

/// Prépare le décodeur vidéo (créé, configuré sur une surface factice, démarré) pour la vidéo sélectionnée.
/// H.264 exclu : sa configuration (SPS/PPS) n'existe que dans le fichier.
const WARM_OFF: bool = true;

pub fn warm(mime: &str, w: i32, h: i32, col: i32, _win: usize) {
    // désactivé : sur la Xiaomi (AV1 4K60), un décodeur démarré sur la surface factice puis rebranché sur la vraie
    // surface ralentit puis cesse de sortir des images (image figée, le son continue) ; lancé directement, le même
    // flux tient 60 img/s. Piste à reprendre sans ce défaut (A_FAIRE)
    if w > 0 {
        pre_create(mime, w, h);
    }
    if WARM_OFF || mime == "video/avc" || w <= 0 {
        return;
    }
    let key = format!("{mime}#{col}");
    let mut g = WARM.lock().unwrap();
    if g.as_ref().is_some_and(|x| x.0 == key && x.1 == w && x.2 == h) {
        return;
    }
    if let Some((.., c, r)) = g.take() {
        free_warm(c, r);
    }
    let Some((r, rw)) = reader(2) else { return };
    let t = now_ns();
    match unsafe { codec(mime, w, h, &[], (0, 0), rw as *mut ANativeWindow, 0, col) } {
        Some(c) => {
            l!("décodeur {mime} {w}x{h}{} préparé d'avance en {} ms", if col > 0 { " HDR" } else { "" }, (now_ns() - t) / 1_000_000);
            *g = Some((key, w, h, c as usize, r));
        }
        None => unsafe { AImageReader_delete(r as _) },
    }
}

/// Libère le décodeur préparé.
pub fn drop_warm() {
    if let Some((.., c, r)) = WARM.lock().unwrap().take() {
        free_warm(c, r);
    }
}

/// Décodeur préparé pour cette vidéo, rebranché sur la surface vidéo `win` ; None : à créer.
fn take_warm(mime: &str, w: i32, h: i32, win: usize) -> Option<*mut AMediaCodec> {
    let key = format!("{mime}#{}", VCOLOR.load(Relaxed));
    let mut g = WARM.lock().unwrap();
    if !g.as_ref().is_some_and(|x| x.0 == key && x.1 == w && x.2 == h) {
        return None;
    }
    let (.., c, r) = g.take()?;
    drop(g);
    let e = unsafe { AMediaCodec_setOutputSurface(c as _, win as *mut ANativeWindow) };
    if e != 0 {
        l!("v décodeur préparé : rebranchement sur la surface impossible ({e})");
        free_warm(c, r);
        return None;
    }
    // le lecteur factice n'a plus de producteur : libéré un peu plus tard (par prudence)
    std::thread::spawn(move || {
        sleep(Duration::from_secs(2));
        unsafe { AImageReader_delete(r as _) };
    });
    Some(c as *mut AMediaCodec)
}

fn get_range(url: &str, n: u64) -> Option<Vec<u8>> {
    let (host, path) = net::split(url);
    let mut c = net::pool_take(&host).map(Ok).unwrap_or_else(|| net::Conn::open(&host)).ok()?;
    let r = c.get(&format!("{path}&range=0-{}", n - 1)).ok()?;
    if r.status != 200 && r.status != 206 {
        return None;
    }
    let len = r.len?;
    let mut b = vec![0u8; len as usize];
    let mut o = 0;
    while o < b.len() {
        match c.body(&mut b[o..]) {
            Ok(k) => o += k,
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(_) => return None,
        }
    }
    net::pool_put(c); // connexion gardée ouverte pour le clic
    Some(b)
}

/// Télécharge d'avance le début des deux flux (vidéo 1 Mo, audio 64 Ko), en parallèle.
pub fn prefetch(v: String, a: String) {
    static BUSY: Mutex<Vec<String>> = Mutex::new(Vec::new());
    if v.contains("&live=1") || PRE.lock().unwrap().iter().any(|x| x.0 == v) {
        return;
    }
    {
        let mut b = BUSY.lock().unwrap();
        if b.contains(&v) {
            return; // déjà en cours pour cette vidéo
        }
        b.push(v.clone());
    }
    let done = |v: &str| BUSY.lock().unwrap().retain(|x| x != v);
    let t = now_ns();
    let a2 = a.clone();
    let ha = std::thread::spawn(move || get_range(&a2, PRE_A));
    let bv = get_range(&v, PRE_V);
    let ba = ha.join().ok().flatten();
    done(&v);
    if let (Some(bv), Some(ba)) = (bv, ba) {
        l!("préchargé {} Ko + {} Ko en {} ms", bv.len() >> 10, ba.len() >> 10, (now_ns() - t) / 1_000_000);
        let mut g = PRE.lock().unwrap();
        g.retain(|x| x.0 != v);
        g.push((v, Arc::new(bv), Arc::new(ba)));
        if g.len() > 3 {
            g.remove(0);
        }
    }
}

fn take_pre(v: &str) -> Option<(Arc<Vec<u8>>, Arc<Vec<u8>>)> {
    PRE.lock().unwrap().iter().find(|x| x.0 == v).map(|x| (x.1.clone(), x.2.clone()))
}

/// Tuyaux de la génération courante [vidéo, audio] : les décodeurs les reprennent après un saut.
static PIPES: Mutex<[Option<Arc<Pipe>>; 2]> = Mutex::new([None, None]);
/// Octets de vidéo d'avance voulus avant de lancer le son (≈ 0,8 s au débit moyen du flux, 3 Mo au plus ; 1,6 s
/// coûtait 300 ms d'image figée au départ d'une 4K, et le rattrapage du décodeur gère désormais un départ serré).
static VNEED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Débit d'un flux d'après son adresse (« clen » octets, « dur » secondes) : avance à attendre.
fn note_rate(url: &str) {
    let q = |k: &str| net::param(url, k).and_then(|v| v.parse::<f64>().ok());
    let need = match (q("clen"), q("dur")) {
        (Some(n), Some(d)) if d > 0.5 => (n / d * 0.8).min((3 << 20) as f64) as usize,
        // durée inconnue : 1,5 Mo (assez pour la 4K la plupart du temps)
        (Some(_), None) => 3 << 19,
        _ => 0,
    };
    l!("avance vidéo voulue avant le son : {} Ko", need >> 10);
    VNEED.store(need, Relaxed);
}

/// Saut dans la vidéo sans rien recréer : nouvelle génération, nouveaux téléchargements (en-tête puis
/// fragment visé) ; les décodeurs vident leurs tampons (flush) et relisent l'en-tête, l'image courante
/// reste affichée jusqu'à la première image au point visé.
pub fn seek_inplace(v: String, a: String, t_us: i64, jump: [Option<(u64, u64)>; 2]) -> Vec<JoinHandle<()>> {
    note_rate(&v);
    crate::GEN.fetch_add(1, Relaxed);
    SKIP_US.store(t_us, Relaxed);
    VREADY.store(false, Relaxed);
    HASCLK.store(false, Relaxed);
    *CLOCK.lock().unwrap() = (0, 0, false);
    UPAUSE.store(false, Relaxed);
    let (vp, ap) = (Arc::new(Pipe::new()), Arc::new(Pipe::new()));
    *PIPES.lock().unwrap() = [Some(vp.clone()), Some(ap.clone())];
    vec![spawn("dl-v", move || dl(v, vp, 40 << 20, "v", jump[0])), spawn("dl-a", move || dl(a, ap, 2 << 20, "a", jump[1]))]
}

/// Nouveau tuyau d'un flux après un saut (attend qu'il soit publié).
fn next_pipe(k: usize, old: &Arc<Pipe>) -> Option<Arc<Pipe>> {
    loop {
        if STOP.load(Relaxed) {
            return None;
        }
        if let Some(p) = PIPES.lock().unwrap()[k].clone() {
            if p.epoch != old.epoch && p.epoch == crate::GEN.load(Relaxed) {
                return Some(p);
            }
        }
        sleep(Duration::from_millis(2));
    }
}

fn ademux(s: &mut Src, mp4: bool) -> Option<Dm> {
    if mp4 {
        Some(Dm::M(Mp4::open(s)?))
    } else {
        let mut wb = Webm::open(s)?;
        wb.want = wb.tracks.iter().find(|t| t.codec == "A_OPUS")?.num;
        Some(Dm::W(wb))
    }
}

/// Flux audio en cours (pause / reprise instantanées depuis l'interface).
static ASTREAM: std::sync::atomic::AtomicPtr<AAudioStream> = std::sync::atomic::AtomicPtr::new(null_mut());
/// Instant de la dernière reprise : seuls les horodatages audio postérieurs font repartir l'horloge.
static RESUMED: AtomicI64 = AtomicI64::new(0);

/// Pause / reprise immédiates : le son s'arrête, l'horloge gèle, la vidéo garde sa dernière image.
pub fn pause_now(p: bool) {
    UPAUSE.store(p, Relaxed);
    let st = ASTREAM.load(Relaxed);
    if p {
        freeze_clock();
    } else {
        RESUMED.store(now_ns(), Relaxed);
        // horloge gelée (pause) : elle repart tout de suite depuis là
        let c = *CLOCK.lock().unwrap();
        if HASCLK.load(Relaxed) && !c.2 && !TUN.load(Relaxed) {
            prov_clock(c.0, true);
        }
    }
    if !st.is_null() {
        unsafe {
            if p {
                AAudioStream_requestPause(st);
            } else {
                AAudioStream_requestStart(st);
            }
        }
    }
}

/// En-tête audio + décodeur (Opus/WebM ou AAC/MP4) ; enregistre l'index de recherche.
fn aopen(s: &mut Src, mp4: bool) -> Option<(*mut AMediaCodec, Dm, i32, i32)> {
    if mp4 {
        let m = Mp4::open(s)?;
        let (rate, ch) = (if m.rate > 0 { m.rate } else { 44100 }, m.ch.max(1));
        l!("a en-tête {} {rate} Hz {ch} can. {} ms", m.mime, ms());
        let cs: Vec<&[u8]> = m.csd.iter().map(|x| x.as_slice()).collect();
        let c = unsafe { codec(m.mime, 0, 0, &cs, (rate, ch), null_mut(), 0, 0)? };
        if !m.idx.is_empty() {
            IDX.lock().unwrap()[1] = Some((m.hdr_end, m.idx.clone()));
        }
        Some((c, Dm::M(m), rate, ch))
    } else {
        let mut wb = Webm::open(s)?;
        let t = wb.tracks.iter().find(|t| t.codec == "A_OPUS")?;
        wb.want = t.num;
        let (rate, ch) = (if t.rate > 0 { t.rate } else { 48000 }, t.ch.max(1));
        let pre = if t.private.len() >= 12 { u16::from_le_bytes([t.private[10], t.private[11]]) as u64 } else { 312 };
        let delay = if t.delay > 0 { t.delay } else { pre * 1_000_000_000 / 48000 };
        let preroll = if t.preroll > 0 { t.preroll } else { 80_000_000 };
        let (d1, d2) = ((delay as i64).to_le_bytes(), (preroll as i64).to_le_bytes());
        let private = t.private.clone();
        l!("a en-tête opus {rate} Hz {ch} can. {} ms", ms());
        let c = unsafe { codec("audio/opus", 0, 0, &[&private, &d1, &d2], (rate, ch), null_mut(), 0, 0)? };
        if !wb.idx.is_empty() {
            IDX.lock().unwrap()[1] = Some((wb.hdr_end, wb.idx.clone()));
        }
        Some((c, Dm::W(wb), rate, ch))
    }
}

/// Vidéo synchronisée par l'appli : chaque image est présentée (releaseOutputBufferAtTime) à l'instant
/// donné par l'horloge du son. Pause = horloge gelée, l'image affichée reste ; reprise sans rien recréer.
fn video(mut p: Arc<Pipe>, win: usize, mp4: bool, au: bool) -> Option<()> {
    let (mut s, mut dm, mime, w, h, csd) = vopen(&p, mp4)?;
    l!("v en-tête {mime} {w}x{h} {} ms", ms());
    stats(|x| *x = Stats { mime: mime.to_owned(), w, h, ..Default::default() });
    let c = match take_warm(mime, w, h, win) {
        Some(c) => {
            l!("v décodeur préparé d'avance réutilisé {} ms", ms());
            c
        }
        None => {
            // aperçu (autre taille) : le décodeur préparé pour la vraie lecture est gardé (il n'occupe pas la surface)
            let cs: Vec<&[u8]> = csd.iter().map(|x| x.as_slice()).collect();
            // la mémoire 4K du décodeur précédent peut mettre un instant à revenir : jusqu'à 3 essais
            let mut got = None;
            for k in 0..3 {
                if STOP.load(Relaxed) {
                    break;
                }
                // un décodeur (l'aperçu) se ferme encore en arrière-plan : on attend sa fin AVANT le premier essai.
                // La puce MStar n'a qu'une mémoire d'affichage (« dispBuf ») : le décodeur 4K créé d'avance, configuré
                // pendant que l'aperçu la tenait encore, échouait ensuite en silence (écran noir, 0 image), puis la
                // mémoire 4K ne revenait plus (relances en boucle). Coût : la fin de fermeture de l'aperçu (~150 ms).
                if k > 0 || CLOSING.load(Relaxed) > 0 {
                    if CLOSING.load(Relaxed) > 0 {
                        let t = now_ns();
                        while CLOSING.load(Relaxed) > 0 && now_ns() - t < 1_500_000_000 && !STOP.load(Relaxed) {
                            sleep(Duration::from_millis(2));
                        }
                        l!("v attente de la fermeture du décodeur précédent {} ms", (now_ns() - t) / 1_000_000);
                    } else {
                        sleep(Duration::from_millis(400));
                    }
                }
                got = unsafe { codec(mime, w, h, &cs, (0, 0), win as *mut ANativeWindow, 0, VCOLOR.load(Relaxed)) };
                if got.is_some() {
                    break;
                }
            }
            let Some(c) = got else {
                if !STOP.load(Relaxed) {
                    crate::ui::send(crate::ui::Ev::DecFail);
                }
                return None;
            };
            l!("v décodeur prêt {} ms", ms());
            c
        }
    };
    let mut info = BufInfo::default();
    let mut held: Option<(usize, i64)> = None;
    let (mut inp, mut first, mut rend, mut drop_, mut tot_drop, mut skipped) = (true, true, 0u32, 0u32, 0u32, 0u32);
    // rattrapage du décodeur juste après un démarrage ou une recherche : horloge gelée (son en pause) le temps que
    // les images rejoignent le son, au lieu de les jeter une à une pendant une ou deux secondes (4K AV1)
    let (mut first_at, mut late, mut catching) = (0i64, 0u32, false);
    let mut last = now_ns();
    // décodeur en panne sans le dire (erreur interne après un démarrage réussi) : aucune image au bout de 6 s alors
    // que le tampon est plein, ou erreurs à répétition → relance par l'interface (avant : écran noir sans fin)
    let (mut wait_from, mut errs, mut failed) = (now_ns(), 0u32, false);
    while !STOP.load(Relaxed) {
        if first && skipped == 0 && !UPAUSE.load(Relaxed) && now_ns() - wait_from > 6_000_000_000 && p.len() > 1 << 20 {
            l!("v aucune image en {} s, tampon {} Ko : décodeur en panne", (now_ns() - wait_from) / 1_000_000_000, p.len() >> 10);
            failed = true;
            break;
        }
        if p.dead() {
            wait_from = now_ns();
            // saut : on vide le décodeur (l'image affichée reste) et on relit l'en-tête du nouveau flux
            let Some(np) = next_pipe(0, &p) else { break };
            unsafe { AMediaCodec_flush(c) };
            held = None;
            p = np;
            // un autre saut pendant la lecture de l'en-tête : on passe au plus récent au lieu d'abandonner
            let Some((s2, d2, ..)) = vopen(&p, mp4) else {
                if p.dead() && !STOP.load(Relaxed) {
                    continue;
                }
                break;
            };
            (s, dm) = (s2, d2);
            (inp, first, skipped) = (true, true, 0);
            // rattrapage interrompu par ce saut : l'horloge ne doit pas rester gelée
            if std::mem::take(&mut catching) {
                PAUSE.store(false, Relaxed);
            }
            late = 0;
            continue;
        }
        if inp {
            inp = unsafe { feed(c, &mut dm, &mut s) };
        }
        if held.is_none() {
            let o = unsafe { AMediaCodec_dequeueOutputBuffer(c, &mut info, 5000) };
            // -1 à -3 : rien encore, format ou tampons changés ; en deçà : décodeur en erreur
            errs = if o < -3 { errs + 1 } else { 0 };
            if errs >= 50 {
                l!("v décodeur en erreur ({o}) à répétition");
                failed = true;
                break;
            }
            if o >= 0 {
                if info.flags & 4 != 0 {
                    unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, false) };
                    // vraie fin de la vidéo (pas un arrêt) : l'interface enchaîne la suivante
                    if !STOP.load(Relaxed) && !p.dead() {
                        END_MS.store(media_now().map_or(i64::MAX, |m| m / 1000), Relaxed);
                        crate::ui::send(crate::ui::Ev::Ended);
                    }
                    // décodeur gardé ouvert : la dernière image reste à l'écran (l'arrêter vide la surface) ;
                    // un saut en arrière le relance
                    while !STOP.load(Relaxed) && !p.dead() {
                        sleep(Duration::from_millis(20));
                    }
                    END_MS.store(-1, Relaxed);
                    continue;
                }
                // recherche précise : les images avant la cible sont décodées (dépendances) mais pas affichées
                if info.pts < SKIP_US.load(Relaxed) {
                    // première image décodée loin avant la cible (image clé du fragment) : affichée tout de suite,
                    // l'écran suit le saut au lieu de rester figé sur l'ancienne image le temps du décodage
                    let show = first && skipped == 0 && SKIP_US.load(Relaxed) - info.pts > 400_000;
                    unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, show) };
                    skipped += 1;
                    continue;
                }
                if first {
                    first = false;
                    l!("v PREMIÈRE IMAGE {} ms (pts {}, {skipped} sautées)", ms(), info.pts);
                    VREADY.store(true, Relaxed);
                    first_at = now_ns();
                    if !au {
                        set_clock(info.pts, now_ns());
                    }
                    unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, true) };
                    rend += 1;
                    continue;
                }
                held = Some((o as usize, info.pts));
            } else if o == -2 {
                let f = unsafe { AMediaCodec_getOutputFormat(c) };
                l!("v format sortie {}", unsafe { CStr::from_ptr(AMediaFormat_toString(f)) }.to_string_lossy());
                unsafe { AMediaFormat_delete(f) };
            }
        }
        if let (true, Some((o, pts))) = (catching, held) {
            // rattrapage : horloge gelée, les images en retard sont jetées sans attendre ; la première à l'heure
            // est affichée et le son repart
            let mn = media_now().unwrap_or(pts);
            unsafe { AMediaCodec_releaseOutputBuffer(c, o, pts >= mn - 40_000) };
            held = None;
            if pts >= mn - 40_000 {
                rend += 1;
                catching = false;
                late = 0;
                l!("v rattrapage terminé ({} ms)", (now_ns() - first_at) / 1_000_000);
                PAUSE.store(false, Relaxed);
                RESUMED.store(now_ns(), Relaxed);
                let st = ASTREAM.load(Relaxed);
                if !st.is_null() && !UPAUSE.load(Relaxed) {
                    unsafe { AAudioStream_requestStart(st) };
                    let c = *CLOCK.lock().unwrap();
                    prov_clock(c.0, true);
                }
            } else {
                drop_ += 1;
            }
            continue;
        }
        if let Some((o, pts)) = held {
            match media_now() {
                Some(mn) if clock_running() => {
                    let now = now_ns();
                    // écart en temps réel : l'écart en temps média divisé par la vitesse
                    let d = ((pts - mn) as f64 * 1000.0 / speed()) as i64;
                    if d < -40_000_000 {
                        late += 1;
                        // décodeur en retard : juste après le départ (2 images), ou en cours de lecture (6 images de
                        // suite : sinon chaque image arrivait en retard et était jetée, image figée et son qui
                        // continue tant que le décodeur ne va pas plus vite que la vidéo)
                        let early = now - first_at < 4_000_000_000 && d > -3_000_000_000 && late >= 2;
                        if d < -150_000_000 && (early || late >= 6) && p.len() >= 256 << 10 && !UPAUSE.load(Relaxed) {
                            if !early {
                                l!("v retard {} ms en cours de lecture : rattrapage", -d / 1_000_000);
                            }
                            // on gèle l'horloge le temps que le décodeur rattrape
                            freeze_clock();
                            PAUSE.store(true, Relaxed);
                            let st = ASTREAM.load(Relaxed);
                            if !st.is_null() {
                                unsafe { AAudioStream_requestPause(st) };
                            }
                            catching = true;
                            continue;
                        }
                        if d < -150_000_000 && p.len() < 256 << 10 && !p.ended() && !UPAUSE.load(Relaxed) {
                            // famine réseau : horloge gelée, son en pause, on attend des données
                            freeze_clock();
                            PAUSE.store(true, Relaxed);
                            let st = ASTREAM.load(Relaxed);
                            if !st.is_null() {
                                unsafe { AAudioStream_requestPause(st) };
                            }
                            let t = now_ns();
                            // réserve : 2 Mo en direct ; sinon ≈ 3 s au débit du flux (entre 1,5 et 8 Mo)
                            let want = if LIVE.load(Relaxed) { 2 << 20 } else { (VNEED.load(Relaxed) * 4).clamp(3 << 19, 8 << 20) };
                            // assez de réserve, ou 1 Mo après 1,2 s (juste après un saut, le débit monte encore) ;
                            // un nouveau saut en sort aussitôt
                            while !STOP.load(Relaxed) && !p.ended() && !p.dead() && p.len() < want && !(p.len() >= 1 << 20 && now_ns() - t > 1_200_000_000) {
                                sleep(Duration::from_millis(10));
                            }
                            l!("v REBUFFER {} ms", (now_ns() - t) / 1_000_000);
                            PAUSE.store(false, Relaxed);
                            RESUMED.store(now_ns(), Relaxed);
                            if !st.is_null() && !UPAUSE.load(Relaxed) {
                                unsafe { AAudioStream_requestStart(st) };
                                let c = *CLOCK.lock().unwrap();
                                prov_clock(c.0, true);
                            }
                            continue;
                        }
                        unsafe { AMediaCodec_releaseOutputBuffer(c, o, false) };
                        drop_ += 1;
                        held = None;
                    } else if d > 40_000_000 {
                        sleep(Duration::from_nanos((d - 40_000_000).min(8_000_000) as u64));
                    } else {
                        unsafe { AMediaCodec_releaseOutputBufferAtTime(c, o, now + d) };
                        rend += 1;
                        held = None;
                        late = 0;
                    }
                }
                // horloge gelée (pause, démarrage) : l'image courante reste affichée
                _ => sleep(Duration::from_millis(4)),
            }
        }
        let now = now_ns();
        if now - last >= 2_000_000_000 {
            tot_drop += drop_;
            let (fps, buf) = (rend as f32 * 1e9 / (now - last) as f32, p.len() >> 10);
            let shown = rend as u64;
            stats(|x| {
                x.fps = fps;
                x.drop = tot_drop;
                x.buf_kb = buf;
                x.frames += shown;
            });
            if !UPAUSE.load(Relaxed) {
                l!("v stat: {:.1} img/s, perdues {drop_} (total {tot_drop}), tampon {} Ko, t={:.1}s", rend as f64 * 1e9 / (now - last) as f64, p.len() >> 10, media_now().unwrap_or(0) as f64 / 1e6);
            }
            rend = 0;
            drop_ = 0;
            last = now;
        }
    }
    close_vcodec(c);
    if failed && !STOP.load(Relaxed) {
        crate::ui::send(crate::ui::Ev::DecFail);
    }
    Some(())
}

/// Décodeurs vidéo en cours de fermeture en arrière-plan.
static CLOSING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Surface factice (lecteur d'images jamais lu) : un décodeur qu'on ferme y est branché, ce qui libère aussitôt la
/// surface vidéo pour le suivant.
fn dummy_win() -> Option<*mut ANativeWindow> {
    // une seule image : le décodeur refuse une surface qui en retient plus qu'il n'en a prévu (2 avec 2 images)
    static W: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let w = *W.get_or_init(|| reader(1).map_or(0, |x| x.1));
    (w != 0).then_some(w as *mut ANativeWindow)
}

/// Fermeture d'un décodeur vidéo : arrêter un décodeur AV1 prend ~130 ms (l'aperçu retardait d'autant le lancement
/// de la vidéo) ; détaché de la surface vidéo, il se ferme en arrière-plan pendant que le suivant démarre.
fn close_vcodec(c: *mut AMediaCodec) {
    let t = now_ns();
    let r = dummy_win().map_or(i32::MIN, |w| unsafe { AMediaCodec_setOutputSurface(c, w) });
    let det = r == 0;
    if !det {
        l!("v détachement impossible ({})", if r == i32::MIN { "pas de surface factice".to_owned() } else { r.to_string() });
    }
    let close = move |c: usize| {
        let c = c as *mut AMediaCodec;
        unsafe {
            AMediaCodec_stop(c);
            AMediaCodec_delete(c);
        }
    };
    if det {
        CLOSING.fetch_add(1, Relaxed);
        let cu = c as usize;
        std::thread::spawn(move || {
            close(cu);
            l!("v décodeur fermé en arrière-plan en {} ms", (now_ns() - t) / 1_000_000);
            CLOSING.fetch_sub(1, Relaxed);
        });
        l!("v décodeur détaché en {} ms", (now_ns() - t) / 1_000_000);
    } else {
        close(c as usize);
        l!("v décodeur fermé en {} ms", (now_ns() - t) / 1_000_000);
    }
}

/// Son (AAudio, mode économie d'énergie) : horloge maître de la lecture.
/// Sortie son AAudio (16 bits, `ch` canaux à `rate` Hz).
fn aaudio_open(rate: i32, ch: i32) -> Option<*mut AAudioStream> {
    unsafe {
        let mut b = null_mut();
        AAudio_createStreamBuilder(&mut b);
        AAudioStreamBuilder_setFormat(b, 1);
        AAudioStreamBuilder_setChannelCount(b, ch);
        AAudioStreamBuilder_setSampleRate(b, rate);
        // POWER_SAVING : gros tampon, peu de réveils CPU (le mode normal, essayé : même latence de départ sur la TV,
        // et des coupures)
        AAudioStreamBuilder_setPerformanceMode(b, 11);
        // usage « média », type « film » : Android 9 et plus (Android 8 : média par défaut)
        let a = crate::ffi::api28();
        if let Some(f) = a.audio_set_usage {
            f(b, 1);
        }
        if let Some(f) = a.audio_set_content_type {
            f(b, 3);
        }
        let mut st = null_mut();
        let r = AAudioStreamBuilder_openStream(b, &mut st);
        AAudioStreamBuilder_delete(b);
        if r != 0 {
            l!("aaudio open {r}");
            return None;
        }
        Some(st)
    }
}

fn audio(p: Arc<Pipe>, mp4: bool) -> Option<()> {
    let mut s = Src::new(p.clone());
    let (c, mut dm, rate, ch) = aopen(&mut s, mp4)?;
    let Some(mut st) = aaudio_open(rate, ch) else {
        unsafe {
            AMediaCodec_stop(c);
            AMediaCodec_delete(c);
        }
        return None;
    };
    ARATE.store(rate, Relaxed);
    let mut info = BufInfo::default();
    let (mut inp, mut started, mut nclk) = (true, false, 0u32);
    // (trame de sortie, temps média µs, vitesse) : la position jouée donne le temps média
    let mut map: std::collections::VecDeque<(i64, i64, f64)> = std::collections::VecDeque::new();
    let (mut cur_sp, mut sx, mut smedia0) = (1.0f64, None::<crate::stretch::Stretch>, None::<i64>);
    while !STOP.load(Relaxed) {
        if s.p.dead() {
            // saut : sortie audio vidée (sans la fermer), décodeur vidé, en-tête relu ; on repart avec la vidéo
            let old = s.p.clone();
            let Some(np) = next_pipe(1, &old) else { break };
            unsafe {
                // sortie son neuve : vider l'ancienne laissait la position du pilote de la TV en retard des trames
                // jetées (le son et l'image repartaient de plus en plus tard à chaque saut, ~0,35 s de plus par saut)
                ASTREAM.store(null_mut(), Relaxed);
                AAudioStream_requestStop(st);
                AAudioStream_close(st);
                match aaudio_open(rate, ch) {
                    Some(n) => st = n,
                    None => {
                        st = null_mut();
                        break;
                    }
                }
                AMediaCodec_flush(c);
            }
            s = Src::new(np);
            let Some(d2) = ademux(&mut s, mp4) else {
                if s.p.dead() && !STOP.load(Relaxed) {
                    continue;
                }
                break;
            };
            dm = d2;
            (inp, started) = (true, false);
            map.clear();
            if sx.is_some() {
                sx = Some(crate::stretch::Stretch::new(ch as usize, rate as usize, cur_sp));
                smedia0 = None;
            }
            continue;
        }
        if inp {
            let sk = SKIP_US.load(Relaxed);
            inp = unsafe { feed_from(c, &mut dm, &mut s, if sk > 0 { sk - 300_000 } else { i64::MIN }) };
        }
        let o = unsafe { AMediaCodec_dequeueOutputBuffer(c, &mut info, 10_000) };
        if o < 0 {
            continue;
        }
        if info.flags & 4 != 0 {
            // fin : on attend l'arrêt ou un saut en arrière (la vidéo garde sa dernière image)
            unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, false) };
            while !STOP.load(Relaxed) && !s.p.dead() {
                sleep(Duration::from_millis(20));
            }
            continue;
        }
        // recherche précise : on saute le son avant la cible
        if info.pts < SKIP_US.load(Relaxed) {
            unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, false) };
            continue;
        }
        unsafe {
            let mut cap = 0;
            let b = AMediaCodec_getOutputBuffer(c, o as usize, &mut cap).add(info.offset as usize);
            apply_gain(b, info.size);
            let sp = speed();
            if sp != cur_sp {
                cur_sp = sp;
                sx = if sp == 1.0 { None } else { Some(crate::stretch::Stretch::new(ch as usize, rate as usize, sp)) };
                smedia0 = None;
            }
            let w0 = AAudioStream_getFramesWritten(st);
            let (b, fr) = match sx.as_mut() {
                Some(x) => {
                    let m0 = *smedia0.get_or_insert(info.pts);
                    x.out.clear();
                    x.push(std::slice::from_raw_parts(b as *const i16, (info.size / 2) as usize));
                    for (o, ip) in x.marks.drain(..) {
                        map.push_back((w0 + o as i64, m0 + (ip * 1e6 / rate as f64) as i64, cur_sp));
                    }
                    (x.out.as_ptr() as *mut u8, (x.out.len() / ch as usize) as i32)
                }
                None => {
                    map.push_back((w0, info.pts, 1.0));
                    (b, info.size / (2 * ch))
                }
            };
            let mut done = 0;
            if !started {
                done = AAudioStream_write(st, b as _, fr, 0).max(0);
                // première image affichée, et assez de vidéo d'avance pour tenir le rythme (sinon, juste après une
                // recherche, la vidéo en haut débit sautait des images plusieurs secondes) ; 2 s au plus
                let t0 = now_ns();
                let need = VNEED.load(Relaxed);
                let vlen = || PIPES.lock().unwrap()[0].as_ref().map_or(usize::MAX, |p| if p.ended() { usize::MAX } else { p.len() });
                l!("a 1re trame {} ms (image prête {}, avance vidéo {} Ko / {} Ko)", ms(), VREADY.load(Relaxed), vlen().min(1 << 30) >> 10, need >> 10);
                let mut tv = 0;
                while (!VREADY.load(Relaxed) || (vlen() < need && now_ns() - t0 < 2_000_000_000)) && !STOP.load(Relaxed) && !s.p.dead() {
                    if tv == 0 && VREADY.load(Relaxed) {
                        tv = now_ns();
                    }
                    sleep(Duration::from_millis(1));
                }
                l!("a attente image {} ms, avance {} ms", (if tv > 0 { tv } else { now_ns() } - t0) / 1_000_000, if tv > 0 { (now_ns() - tv) / 1_000_000 } else { 0 });
                if s.p.dead() {
                    // nouveau saut avant la première image : on repart sur le plus récent
                    AMediaCodec_releaseOutputBuffer(c, o as usize, false);
                    continue;
                }
                ASTREAM.store(st, Relaxed);
                RESUMED.store(now_ns(), Relaxed);
                if !UPAUSE.load(Relaxed) {
                    AAudioStream_requestStart(st);
                    if let Some(&(_, m, _)) = map.front() {
                        prov_clock(m, false);
                    }
                }
                started = true;
                l!("a SON + VIDÉO DÉMARRÉS {} ms", ms());
            }
            // en pause, l'écriture bloque simplement (le flux ne consomme plus) ; un saut (pipe mort) l'interrompt :
            // sans ça, après une avance rapide (vidéo mise en pause le temps de choisir), le son restait bloqué
            // sur le flux en pause et la vidéo ne repartait qu'au prochain pause / lecture
            while done < fr && !STOP.load(Relaxed) && !s.p.dead() {
                let k = AAudioStream_write(st, b.add((done * 2 * ch) as usize) as _, fr - done, 20_000_000);
                if k < 0 {
                    l!("aaudio write {k}");
                    break;
                }
                if k == 0 {
                    // flux en pause : l'écriture rend la main sans attendre sur cette TV (le fil tournait à vide,
                    // un cœur entier pendant toute la pause)
                    sleep(Duration::from_millis(10));
                }
                done += k;
            }
            AMediaCodec_releaseOutputBuffer(c, o as usize, false);
            // saut pendant l'écriture : l'ancienne correspondance ne doit pas remettre l'horloge à l'ancienne position
            if s.p.dead() {
                continue;
            }
            let (mut pos, mut tn) = (0i64, 0i64);
            if !UPAUSE.load(Relaxed) && !PAUSE.load(Relaxed) && AAudioStream_getTimestamp(st, 1, &mut pos, &mut tn) == 0 && tn > RESUMED.load(Relaxed) {
                while map.len() > 1 && map[1].0 <= pos {
                    map.pop_front();
                }
                if let Some(&(o, m, s)) = map.front().filter(|x| x.0 <= pos) {
                    let mt = m + ((pos - o) as f64 * 1e6 / rate as f64 * s) as i64;
                    prov_fix(mt, tn);
                    set_clock(mt, tn);
                }
            }
            nclk += 1;
            if nclk % 500 == 0 {
                l!("a xruns {}", AAudioStream_getXRunCount(st));
            }
        }
    }
    ASTREAM.store(null_mut(), Relaxed);
    // sortie son et décodeur fermés en arrière-plan (~100 ms sur la TV : l'arrêt de l'aperçu retardait d'autant la
    // vidéo lancée)
    let (su, cu) = (st as usize, c as usize);
    std::thread::spawn(move || unsafe {
        let (st, c) = (su as *mut AAudioStream, cu as *mut AMediaCodec);
        if !st.is_null() {
            AAudioStream_requestStop(st);
            AAudioStream_close(st);
        }
        AMediaCodec_stop(c);
        AMediaCodec_delete(c);
    });
    Some(())
}

/// Vidéo en mode tunneled : on ne fait que remplir l'entrée, la puce affiche et synchronise sur l'audio.
fn video_t(p: Arc<Pipe>, win: usize, mp4: bool) -> Option<()> {
    let (mut s, mut dm, mime, w, h, csd) = vopen(&p, mp4)?;
    l!("v en-tête {mime} {w}x{h} {} ms", ms());
    stats(|x| *x = Stats { mime: mime.to_owned(), w, h, tun: true, ..Default::default() });
    while SID.load(Relaxed) == 0 && !STOP.load(Relaxed) {
        sleep(Duration::from_millis(1));
    }
    let sid = SID.load(Relaxed);
    let cs: Vec<&[u8]> = csd.iter().map(|x| x.as_slice()).collect();
    let c = unsafe { codec(mime, w, h, &cs, (0, 0), win as *mut ANativeWindow, sid, VCOLOR.load(Relaxed))? };
    l!("v décodeur TUNNELED prêt {} ms (session {sid})", ms());
    let mut info = BufInfo::default();
    let (mut inp, mut last, mut started) = (true, now_ns(), 0i64);
    let mut s0 = s.pos;
    while !STOP.load(Relaxed) {
        if UPAUSE.load(Relaxed) {
            // pause : sur cette puce l'image ne suit pas la pause du son en mode tunneled ;
            // on cesse donc de l'alimenter (dernière trame figée), la reprise relance à la position exacte
            sleep(Duration::from_millis(10));
            continue;
        }
        if inp {
            inp = unsafe { feed(c, &mut dm, &mut s) };
        }
        if !VREADY.load(Relaxed) && s.pos > 64 << 10 {
            VREADY.store(true, Relaxed);
            started = now_ns();
            l!("v premières trames en file {} ms", ms());
        }
        // famine réseau : pause matérielle (audio + vidéo) le temps de refaire du tampon
        if started > 0 && now_ns() - started > 3_000_000_000 && inp && p.len() == 0 && !p.ended() {
            PAUSE.store(true, Relaxed);
            let t = now_ns();
            let want = if LIVE.load(Relaxed) { 2 << 20 } else { 8 << 20 };
            while !STOP.load(Relaxed) && !p.ended() && p.len() < want {
                sleep(Duration::from_millis(10));
            }
            l!("v REBUFFER {} ms", (now_ns() - t) / 1_000_000);
            PAUSE.store(false, Relaxed);
        }
        let o = unsafe { AMediaCodec_dequeueOutputBuffer(c, &mut info, 8000) };
        if o >= 0 {
            unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, true) };
        } else if o == -2 {
            let f = unsafe { AMediaCodec_getOutputFormat(c) };
            l!("v format sortie {}", unsafe { CStr::from_ptr(AMediaFormat_toString(f)) }.to_string_lossy());
            unsafe { AMediaFormat_delete(f) };
        }
        let now = now_ns();
        if now - last >= 2_000_000_000 {
            let ap = jv::apos();
            let buf = p.len() >> 10;
            stats(|x| x.buf_kb = buf);
            l!("v stat tunneled: entrée {:.2} Mo/s, tampon {} Ko, position audio {:.2}s", (s.pos - s0) as f64 * 1e3 / (now - last) as f64, p.len() >> 10, ap as f64 / 48000.0);
            s0 = s.pos;
            last = now;
        }
    }
    unsafe {
        AMediaCodec_stop(c);
        AMediaCodec_delete(c);
    }
    jv::detach();
    Some(())
}

/// Audio pour le mode tunneled : AudioTrack HW_AV_SYNC, écritures horodatées.
fn audio_t(p: Arc<Pipe>, mp4: bool) -> Option<()> {
    // la session audio est réservée tout de suite (la vidéo en a besoin pour se configurer),
    // l'AudioTrack n'est créé qu'une fois la fréquence connue (48 kHz Opus / 44,1 kHz AAC)
    let sid = jv::sid();
    if sid <= 0 {
        jv::detach();
        return None;
    }
    SID.store(sid, Relaxed);
    let r = audio_t2(p, mp4, sid);
    jv::ar();
    jv::detach();
    r
}

fn audio_t2(p: Arc<Pipe>, mp4: bool, sid: i32) -> Option<()> {
    let mut s = Src::new(p);
    let (c, mut dm) = if mp4 {
        let m = Mp4::open(&mut s)?;
        let (rate, ch) = (if m.rate > 0 { m.rate } else { 44100 }, m.ch.max(1));
        l!("a en-tête {} {rate} Hz {ch} can. {} ms", m.mime, ms());
        let cs: Vec<&[u8]> = m.csd.iter().map(|x| x.as_slice()).collect();
        let c = unsafe { codec(m.mime, 0, 0, &cs, (rate, ch), null_mut(), 0, 0)? };
        if jv::ao(rate, ch, sid) <= 0 {
            return None;
        }
        ARATE.store(rate, Relaxed);
        if !m.idx.is_empty() {
            IDX.lock().unwrap()[1] = Some((m.hdr_end, m.idx.clone()));
            l!("a index : {} entrées, en-tête {} o", m.idx.len(), m.hdr_end);
        }
        (c, Dm::M(m))
    } else {
        let mut wb = Webm::open(&mut s)?;
        let t = wb.tracks.iter().find(|t| t.codec == "A_OPUS")?;
        wb.want = t.num;
        let (rate, ch) = (if t.rate > 0 { t.rate } else { 48000 }, t.ch.max(1));
        let pre = if t.private.len() >= 12 { u16::from_le_bytes([t.private[10], t.private[11]]) as u64 } else { 312 };
        let delay = if t.delay > 0 { t.delay } else { pre * 1_000_000_000 / 48000 };
        let preroll = if t.preroll > 0 { t.preroll } else { 80_000_000 };
        let (d1, d2) = ((delay as i64).to_le_bytes(), (preroll as i64).to_le_bytes());
        let private = t.private.clone();
        l!("a en-tête opus {rate} Hz {ch} can. {} ms", ms());
        let c = unsafe { codec("audio/opus", 0, 0, &[&private, &d1, &d2], (rate, ch), null_mut(), 0, 0)? };
        if jv::ao(rate, ch, sid) <= 0 {
            return None;
        }
        ARATE.store(rate, Relaxed);
        if !wb.idx.is_empty() {
            IDX.lock().unwrap()[1] = Some((wb.hdr_end, wb.idx.clone()));
            l!("a index : {} entrées, en-tête {} o", wb.idx.len(), wb.hdr_end);
        }
        (c, Dm::W(wb))
    };
    let mut info = BufInfo::default();
    let (mut inp, mut started, mut primed) = (true, false, 0i64);
    while !STOP.load(Relaxed) {
        if inp {
            inp = unsafe { feed(c, &mut dm, &mut s) };
        }
        let o = unsafe { AMediaCodec_dequeueOutputBuffer(c, &mut info, 10_000) };
        if o < 0 {
            continue;
        }
        if info.flags & 4 != 0 {
            break;
        }
        let mut cap = 0;
        let b = unsafe { AMediaCodec_getOutputBuffer(c, o as usize, &mut cap).add(info.offset as usize) };
        apply_gain(b, info.size);
        let (n, ts) = (info.size, info.pts * 1000);
        if info.pts < SKIP_US.load(Relaxed) {
            unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, false) };
            continue;
        }
        let mut done = 0;
        if APTS0.load(Relaxed) < 0 {
            APTS0.store(info.pts, Relaxed);
        }
        if !started {
            done = jv::aw(b, n, ts, false).max(0);
            primed += 1;
            if done < n || (VREADY.load(Relaxed) && primed >= 10) {
                while !VREADY.load(Relaxed) && !STOP.load(Relaxed) {
                    sleep(Duration::from_millis(1));
                }
                jv::ap(true);
                started = true;
                l!("a SON + VIDÉO DÉMARRÉS {} ms ({primed} tampons amorcés)", ms());
            }
        }
        if PAUSE.load(Relaxed) || UPAUSE.load(Relaxed) {
            jv::ap(false);
            while (PAUSE.load(Relaxed) || UPAUSE.load(Relaxed)) && !STOP.load(Relaxed) {
                sleep(Duration::from_millis(5));
            }
            jv::ap(true);
        }
        while started && done < n && !STOP.load(Relaxed) {
            let k = jv::aw(unsafe { b.add(done as usize) }, n - done, ts, true);
            if k < 0 {
                l!("audiotrack write {k}");
                break;
            }
            done += k;
        }
        unsafe { AMediaCodec_releaseOutputBuffer(c, o as usize, false) };
    }
    unsafe {
        AMediaCodec_stop(c);
        AMediaCodec_delete(c);
    }
    Some(())
}
