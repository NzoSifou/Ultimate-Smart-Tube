#[macro_export]
macro_rules! l { ($($t:tt)*) => { $crate::ffi::log(&format!($($t)*)) } }

mod buf;
mod cast;
mod ffi;
mod gl;
mod ic;
mod jv;
mod mp4;
mod key;
mod net;
mod paint;
mod play;
mod stretch;
mod ui;
mod webm;

use jni_sys::{JNIEnv, jboolean, jclass, jint, jobject, jstring};
use std::ffi::CStr;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize};
use jni_sys::jint as Jint;
use std::thread::JoinHandle;

pub static STOP: AtomicBool = AtomicBool::new(false);
/// Génération de lecture (incrémentée à chaque saut dans la vidéo)
pub static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static T0: AtomicI64 = AtomicI64::new(0);
static TH: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());
/// Lectures arrêtées sans attendre (aperçus) dont les fils finissent encore.
static DYING: AtomicUsize = AtomicUsize::new(0);
/// Fenêtre de la SurfaceView vidéo (référence détenue tant que la surface existe)
static VWIN: AtomicUsize = AtomicUsize::new(0);
/// Instant de l'appui sur OK (détection de l'appui long)
static LONG_SENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static OK_AT: AtomicI64 = AtomicI64::new(0);

#[inline]
pub fn now_ns() -> i64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as i64 * 1_000_000_000 + t.tv_nsec as i64
}
pub fn ms() -> i64 {
    (now_ns() - T0.load(Relaxed)) / 1_000_000
}

unsafe fn jstr(env: *mut JNIEnv, s: jstring) -> Option<String> {
    unsafe {
        if s.is_null() {
            return None;
        }
        let p = ((**env).GetStringUTFChars.unwrap())(env, s, null_mut());
        let r = CStr::from_ptr(p).to_string_lossy().into_owned();
        ((**env).ReleaseStringUTFChars.unwrap())(env, s, p);
        if r.is_empty() { None } else { Some(r) }
    }
}

fn stop() {
    STOP.store(true, Relaxed);
    // tuyaux de cette lecture morts pour de bon (même une fois STOP baissé) : ses téléchargements s'arrêtent seuls,
    // sans qu'on les attende (un téléchargement en fin de bloc retardait la lecture suivante de ~80 ms)
    GEN.fetch_add(1, Relaxed);
    let t0 = now_ns();
    let mut s = String::new();
    let mut dl = Vec::new();
    for h in TH.lock().unwrap().drain(..) {
        let n = h.thread().name().unwrap_or("?").to_owned();
        if n.starts_with("dl-") {
            dl.push(h);
            continue;
        }
        let _ = h.join();
        s += &format!(" {n}@{}", (now_ns() - t0) / 1_000_000);
    }
    if !dl.is_empty() {
        std::thread::spawn(move || {
            for h in dl {
                let _ = h.join();
            }
        });
    }
    // un aperçu arrêté en arrière-plan doit être fini avant de relancer (STOP reste levé jusque-là)
    while DYING.load(Relaxed) > 0 {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    if !s.is_empty() || now_ns() - t0 > 5_000_000 {
        l!("arrêt :{s} total {} ms", (now_ns() - t0) / 1_000_000);
    }
}

/// Aperçu muet sur une carte : vidéo seule, sans son ni sortie audio.
/// Aperçu sur une carte : vidéo, avec le son si `a` est donné (réglage « Son de l'aperçu vidéo »).
pub fn play_preview(v: String, a: Option<String>) {
    *CUR.lock().unwrap() = None;
    play::PENDING_MS.store(-1, Relaxed);
    play::SKIP_US.store(-1, Relaxed);
    *play::IDX.lock().unwrap() = [None, None];
    play::SPEED.store(1.0f32.to_bits(), Relaxed);
    play::VCOLOR.store(0, Relaxed);
    T0.store(now_ns(), Relaxed);
    stop();
    STOP.store(false, Relaxed);
    let w = VWIN.load(Relaxed);
    if w == 0 {
        return;
    }
    unsafe { ffi::ANativeWindow_acquire(w as _) };
    *TH.lock().unwrap() = play::start(w, v, a, false, [None, None]);
}

/// Arrêt sans attendre (aperçu quitté en parcourant les cartes) : les fils finissent en arrière-plan.
pub fn play_stop_bg() {
    STOP.store(true, Relaxed);
    let hs: Vec<JoinHandle<()>> = TH.lock().unwrap().drain(..).collect();
    if hs.is_empty() {
        return;
    }
    DYING.fetch_add(1, Relaxed);
    std::thread::spawn(move || {
        for h in hs {
            let _ = h.join();
        }
        DYING.fetch_sub(1, Relaxed);
    });
}

pub fn video_ready() -> bool {
    play::video_ready()
}

/// Numéro de la surface vidéo (incrémenté à chaque nouvelle surface).
static SURF_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn surf_gen() -> u64 {
    SURF_GEN.load(Relaxed)
}

pub fn vwin_ready() -> bool {
    VWIN.load(Relaxed) != 0
}

/// URL de la lecture en cours (pour la recherche dans la vidéo).
static CUR: Mutex<Option<(String, String)>> = Mutex::new(None);

/// Lance la lecture (mode tunneled) sur la surface vidéo.
pub fn play_urls(v: String, a: String) {
    *CUR.lock().unwrap() = Some((v.clone(), a.clone()));
    play::keep_conns(&v, &a);
    play::PENDING_MS.store(-1, Relaxed);
    play::SKIP_US.store(-1, Relaxed);
    // nouvelle vidéo : l'index de recherche de la précédente ne vaut plus (il est conservé pendant les sauts)
    *play::IDX.lock().unwrap() = [None, None];
    play_from(v, a, [None, None]);
}

/// Adresses de la lecture en cours (vidéo, son).
pub fn cur_pair() -> Option<(String, String)> {
    CUR.lock().unwrap().clone()
}

/// Lecture en cours à relancer (nouvelle résolution, même position) : fichier changé chez YouTube, flux
/// abandonné (serveur ou YouTube injoignables, refus à répétition), direct refusé.
pub fn recover(why: &str) {
    l!("lecture à relancer : {why}");
    ui::send(ui::Ev::Recover);
}

/// Relance demandée pour l'adresse `url`, seulement si c'est celle de la lecture en cours (un vieux téléchargeur,
/// d'une lecture déjà remplacée, ne doit pas relancer la nouvelle).
pub fn want_recover(url: &str, why: &str) {
    if CUR.lock().unwrap().as_ref().is_some_and(|(v, a)| v == url || a == url) {
        recover(why);
    }
}

/// Adresse renouvelée (403) pendant la lecture : les sauts suivants partent de la neuve, sans repasser par deux refus.
pub fn cur_renew(old: &str, new: &str) {
    if let Some((v, a)) = CUR.lock().unwrap().as_mut() {
        if v == old {
            *v = new.to_owned();
        } else if a == old {
            *a = new.to_owned();
        }
    }
}

/// Avance / recule : reprise au fragment indexé le plus proche avant `t_ms`. false si la vidéo n'est pas indexée (direct).
pub fn play_seek(t_ms: i64) -> bool {
    // + 999 µs : la position arrive en ms, arrondie vers le bas ; une image clé à 77,6776 s demandée à 77 677 ms
    // tombait avant la clé : saut au fragment précédent, 3 à 4 s décodées pour rien à chaque reprise
    let Some(j) = play::jumps(t_ms.max(0) * 1000 + 999) else { return false };
    let Some((v, a)) = CUR.lock().unwrap().clone() else { return false };
    l!("recherche à {:.1} s", t_ms as f64 / 1000.0);
    play::SKIP_US.store(t_ms.max(0) * 1000, Relaxed);
    if TH.lock().unwrap().iter().any(|h| !h.is_finished()) {
        // lecture en cours : saut sur place, sans recréer décodeurs ni sortie audio (pas d'écran noir)
        let hs = play::seek_inplace(v, a, t_ms.max(0) * 1000, j);
        TH.lock().unwrap().extend(hs);
    } else {
        play_from(v, a, j);
    }
    play::PENDING_MS.store(t_ms, Relaxed);
    true
}

/// Direct : saut à l'heure média `t_ms`, ou retour au bord du direct (None).
pub fn play_live_seek(t_ms: Option<i64>, seg_ms: i64) -> bool {
    let Some((v, a)) = CUR.lock().unwrap().clone() else { return false };
    if !TH.lock().unwrap().iter().any(|h| !h.is_finished()) {
        return false;
    }
    let (seq, t) = match t_ms {
        Some(t) => (Some(play::live_seq(t, seg_ms)), t.max(0)),
        None => (None, 0),
    };
    l!("direct : saut {}", t_ms.map_or("au bord du direct".to_owned(), |t| format!("à {:.1} s (segment {:?})", t as f64 / 1000.0, seq)));
    let hs = play::seek_live(v, a, seq, t * 1000);
    TH.lock().unwrap().extend(hs);
    play::PENDING_MS.store(t_ms.unwrap_or_else(|| play::live_edge_ms().unwrap_or(0) - seg_ms).max(0), Relaxed);
    true
}

pub fn live_edge_ms() -> Option<i64> {
    play::live_edge_ms()
}

/// Démarre la lecture en cours à `t_ms` (reprise) : rien n'est montré ni joué avant la position,
/// puis saut dès que les index des deux flux sont lus (quelques ms après le début).
pub fn play_start_at(t_ms: i64) {
    play::SKIP_US.store(t_ms * 1000, Relaxed);
    play::PENDING_MS.store(t_ms, Relaxed);
    let cur = CUR.lock().unwrap().clone();
    std::thread::spawn(move || {
        let t0 = now_ns();
        while now_ns() - t0 < 3_000_000_000 {
            if *CUR.lock().unwrap() != cur || STOP.load(Relaxed) {
                return;
            }
            let both = play::IDX.lock().unwrap().iter().all(|i| i.is_some());
            if both || (now_ns() - t0 > 800_000_000 && play::jumps(0).is_some()) {
                // reprise sur l'image clé (comme YouTube) : aucune image à décoder pour rien
                let k = play::key_before(t_ms * 1000).map_or(t_ms, |k| k / 1000);
                l!("reprise à {:.1} s (demandée {:.1} s)", k as f64 / 1000.0, t_ms as f64 / 1000.0);
                play_seek(k);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    });
}

static PAUSED_AT: AtomicI64 = AtomicI64::new(-1);

/// Pause / reprise ; renvoie le nouvel état (true = en pause).
/// Pause : son en pause + décodeur vidéo plus alimenté (image figée).
/// Reprise : relance exacte à la position de pause (vidéo indexée), ou au bord du direct.
pub fn play_pause() -> bool {
    // synchro par l'appli : pause et reprise instantanées, sans rien recréer (pas d'écran noir)
    let p = !play::UPAUSE.load(Relaxed);
    if p {
        PAUSED_AT.store(play::pos_ms().unwrap_or(-1), Relaxed);
    }
    play::pause_now(p);
    p
}

/// Focus sur une vidéo : décodeur préparé et début des flux préchargé (hors lecture).
/// Début des flux préchargé seulement (une lecture est en cours : son décodeur occupe la surface). Short suivant.
pub fn prefetch_only(r: net::Res) {
    std::thread::spawn(move || play::prefetch(r.v, r.a));
}

pub fn prepare(r: net::Res) {
    let w = VWIN.load(Relaxed);
    std::thread::spawn(move || {
        play::warm(&r.mime, r.w, r.h, r.color, w);
        play::prefetch(r.v, r.a);
    });
}

/// HDR de la prochaine vidéo (0 SDR, 1 PQ, 2 HLG).
pub fn set_vcolor(c: i32) {
    play::VCOLOR.store(c, Relaxed);
}

/// Vitesse de lecture (0,25 à 2).
/// Gain du son (normalisation du volume de YouTube).
pub fn set_mute(m: bool) {
    play::MUTE.store(m, Relaxed);
}

pub fn set_gain(g: f32) {
    play::GAIN.store(g.clamp(0.1, 2.0).to_bits(), Relaxed);
}

pub fn set_speed(s: f32) {
    play::SPEED.store(s.clamp(0.25, 2.0).to_bits(), Relaxed);
}

pub fn play_pos_ms() -> Option<i64> {
    play::pos_ms()
}

fn play_from(v: String, a: String, jump: [Option<(u64, u64)>; 2]) {
    jv::keep_on(true);
    T0.store(now_ns(), Relaxed);
    stop();
    STOP.store(false, Relaxed);
    let w = VWIN.load(Relaxed);
    if w == 0 {
        l!("pas de surface vidéo");
        return;
    }
    unsafe { ffi::ANativeWindow_acquire(w as _) }; // play::start relâche sa référence à la fin
    // synchro son/image par l'appli : le mode tunneled de la puce MediaTek ne tient la synchro qu'au démarrage
    *TH.lock().unwrap() = play::start(w, v, Some(a), false, jump);
}

pub fn play_stop() {
    stop();
    jv::keep_on(false);
    l!("lecture arrêtée");
}

/// Nom de la TV : « nom|Marque Modèle » (page de liaison de la session web).
static TV_NAME: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn tv_name() -> String {
    TV_NAME.lock().unwrap().clone()
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_nm(env: *mut JNIEnv, _c: jclass, n: jstring) {
    if let Some(n) = unsafe { jstr(env, n) } {
        *TV_NAME.lock().unwrap() = n;
    }
}

/// Capacités détectées par l'appli Java (meilleur format décodé en matériel, définition, cadence, écran HDR).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_hw(env: *mut JNIEnv, _c: jclass, s: jstring) {
    if let Some(s) = unsafe { jstr(env, s) } {
        l!("capacités détectées : {s}");
        ui::set_hw(&s);
    }
}

/// fr.nzosifou.ultimatesmarttube.A.i(filesDir, serveur, idAppareil, idVidéoAuto)
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_i(env: *mut JNIEnv, c: jclass, files: jstring, srv: jstring, dev: jstring, auto: jstring, caps: jstring) {
    if T0.load(Relaxed) == 0 {
        T0.store(now_ns(), Relaxed);
    }
    unsafe { jv::init(env, c) };
    let (files, srv, dev, auto, caps) = unsafe { (jstr(env, files), jstr(env, srv), jstr(env, dev), jstr(env, auto), jstr(env, caps)) };
    l!("init ({} ms)", ms());
    let (files, dev) = (files.unwrap_or_default(), dev.unwrap_or_default());
    // serveur : imposé au lancement (tests ; « onboard » montre l'écran d'accueil), sinon celui choisi à
    // l'accueil ou dans Paramètres › Système (server.txt) ; TV déjà utilisée avant ce fichier : l'adresse d'origine
    let saved = std::fs::read_to_string(format!("{files}/server.txt")).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let used = ["current.txt", "profiles.txt", "me.txt"].iter().any(|f| std::path::Path::new(&format!("{files}/{f}")).exists());
    let (srv, onb) = match (srv, saved) {
        (Some(x), _) if x == "onboard" => (net::srv_norm(ui::SRV_DEFAULT), true),
        (Some(x), _) => (net::srv_norm(&x), false),
        (None, Some(s)) => (s, false),
        (None, None) if used => {
            let s = "192.168.1.124:47820".to_owned();
            let _ = std::fs::write(format!("{files}/server.txt"), &s);
            (s, false)
        }
        (None, None) => (net::srv_norm(ui::SRV_DEFAULT), true),
    };
    l!("serveur {srv}{}", if onb { " (écran d'accueil)" } else { "" });
    net::set_tv(&dev);
    net::set_base(&files);
    ui::start(ui::Cfg {
        base: files.clone(),
        dev0: dev.clone(),
        files,
        srv,
        onb,
        dev,
        auto,
        // capacités de cette TV (MT9632) : AV1, VP9 puis H.264 (vidéos fraîches) en matériel, 4K60, pas de HDR
        caps: caps.unwrap_or_else(|| "c=av01,vp9,avc1&h=2160&fps=60&hdr=0&ac=opus,mp4a".into()),
    });
}

/// Surface de l'interface prête / redimensionnée.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_us(env: *mut JNIEnv, _c: jclass, surf: jobject, w: jint, h: jint) {
    let win = unsafe { ffi::ANativeWindow_fromSurface(env as _, surf as _) } as usize;
    ui::send(ui::Ev::Surf(win, w, h));
}

/// Surface de l'interface détruite : on attend que le thread UI ait lâché son contexte EGL.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_ug(_env: *mut JNIEnv, _c: jclass) {
    let (tx, rx) = std::sync::mpsc::channel();
    ui::send(ui::Ev::Gone(tx));
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_vs(env: *mut JNIEnv, _c: jclass, surf: jobject) {
    let w = unsafe { ffi::ANativeWindow_fromSurface(env as _, surf as _) } as usize;
    SURF_GEN.fetch_add(1, Relaxed);
    let old = VWIN.swap(w, Relaxed);
    if old != 0 {
        unsafe { ffi::ANativeWindow_release(old as _) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_vg(_env: *mut JNIEnv, _c: jclass) {
    stop();
    play::drop_warm();
    ui::send(ui::Ev::Stopped);
    let old = VWIN.swap(0, Relaxed);
    if old != 0 {
        unsafe { ffi::ANativeWindow_release(old as _) };
    }
}

/// Touche télécommande (appui ou relâchement, nombre de répétitions).
/// OK agit au relâchement (l'appui long reste libre pour un menu) ; les flèches agissent à l'appui et se répètent.
/// false = laisser Android la traiter (Retour sur la grille = quitter, volume…).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_k(_env: *mut JNIEnv, _c: jclass, code: jint, down: jboolean, rep: Jint) -> jboolean {
    let ok = matches!(code, 23 | 66 | 96);
    if ok {
        if down != 0 {
            if rep == 0 {
                OK_AT.store(now_ns(), Relaxed);
                LONG_SENT.store(false, Relaxed);
            } else if !LONG_SENT.swap(true, Relaxed) {
                // touche maintenue (répétition) : appui long tout de suite, sans attendre le relâchement
                ui::send(ui::Ev::LongOk);
            }
        } else if !LONG_SENT.swap(false, Relaxed) {
            let held = (now_ns() - OK_AT.load(Relaxed)) / 1_000_000;
            ui::send(if held >= 600 { ui::Ev::LongOk } else { ui::Ev::Key(code) });
        }
        return 1;
    }
    if down == 0 {
        return 0;
    }
    // chiffres (rangée et pavé numérique) et Suppr : code de verrouillage d'un compte
    // (image par image désactivée : CH+ / CH- 166 / 167, Page+ / Page- 92 / 93 à rajouter ici quand elle reviendra)
    let ours = matches!(code, 19..=23 | 66 | 96 | 84 | 231 | 85 | 87 | 88 | 89 | 90 | 126 | 127 | 7..=16 | 144..=153 | 67) || (matches!(code, 4 | 111) && !ui::BACK_EXITS.load(Relaxed));
    if ours {
        ui::send(ui::Ev::Key(code));
    }
    ours as jboolean
}

/// Clavier TV : position du curseur (en caractères UTF-16), à chaque déplacement.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_ks(_env: *mut JNIEnv, _c: jclass, pos: jint) {
    ui::send(ui::Ev::ImeSel(pos.max(0) as usize));
}

/// Clavier TV : texte saisi (à chaque frappe).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_kt(env: *mut JNIEnv, _c: jclass, t: jstring) {
    // texte vide (dernière lettre effacée) : à transmettre aussi (jstr le prend pour une absence de texte)
    ui::send(ui::Ev::ImeText(unsafe { jstr(env, t) }.unwrap_or_default()));
}

/// Clavier TV fermé : 1 = Rechercher, 0 = Retour.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_kd(_env: *mut JNIEnv, _c: jclass, st: jint) {
    ui::send(ui::Ev::ImeDone(st == 1));
}

/// Vidéo à ouvrir (rangée « Continuer à regarder » d'Android TV, notification d'une nouvelle vidéo).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_op(env: *mut JNIEnv, _c: jclass, id: jstring) {
    if let Some(id) = unsafe { jstr(env, id) }.filter(|i| i.len() == 11 || (i.starts_with("sec:") && i.len() < 20)) {
        l!("vidéo demandée par Android TV : {id}");
        ui::send(ui::Ev::Open(id));
    }
}

/// Recherche transmise par l'Assistant Google.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_vq(env: *mut JNIEnv, _c: jclass, q: jstring) {
    if let Some(q) = unsafe { jstr(env, q) } {
        l!("recherche reçue de l'Assistant : {q}");
        ui::send(ui::Ev::Voice(10, q, 0.0));
    }
}

/// Recherche vocale (état, texte, niveau sonore).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_vo(env: *mut JNIEnv, _c: jclass, st: jint, t: jstring, lvl: jni_sys::jfloat) {
    let t = unsafe { jstr(env, t) }.unwrap_or_default();
    ui::send(ui::Ev::Voice(st, t, lvl));
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_fr_nzosifou_ultimatesmarttube_A_x(_env: *mut JNIEnv, _c: jclass) {
    stop();
    ui::send(ui::Ev::Stopped);
}
