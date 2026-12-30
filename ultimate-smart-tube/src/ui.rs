//! Interface TV, mise en page calquée sur l'appli YouTube pour Android TV (sans ses logos ni éléments de marque) :
//! menu d'icônes à gauche (qui décale le contenu en se dépliant), barre de recherche, rangées titrées de grandes
//! cartes 16:9, lecteur avec commandes navigables. Défilements, menu et commandes sont animés (amorti ~200 ms).
//! Un thread « ui » possède le contexte GL ; réseau et miniatures lui parlent par messages.
//! On ne redessine que si l'écran change ou s'anime ; au repos (et pendant la lecture sans commandes), rien.
use crate::gl::{Gl, Rgba};
use crate::{ms, net};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU8};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[path = "ui_yt.rs"]
mod yt;
#[path = "ui_look.rs"]
mod look;
#[path = "ui_deco.rs"]
mod deco;
pub use yt::set_hw;
use crate::ic;

pub enum Ev {
    /// accès au serveur retiré dans le panneau : retour à l'écran d'accueil
    Revoked,
    Surf(usize, i32, i32),
    Gone(Sender<()>),
    Key(i32),
    LongOk,
    Subs(Vec<Item>, bool),
    Home(Vec<Row>, bool),
    /// accueil sans vidéos (compte neuf) : message de YouTube (titre, texte)
    HomeNudge(Option<(String, String)>),
    HomeErr(String),
    Login(String, String),
    Thumb(String, i32, i32, Vec<u8>),
    /// miniature non reçue (serveur injoignable, 502, image illisible) : redemandée plus tard
    ThumbFail(String),
    Resolved(String, net::Res, bool),
    /// vidéo en cours résolue de nouveau (son fichier a changé chez YouTube) : relance à la position (ms)
    Refetched(String, net::Res, i64),
    /// commande du téléphone (cast) ; code d'association reçu (None : échec)
    Cast(String),
    CastCode(Option<String>),
    /// historique : session liée depuis la page du serveur (nom du compte web) ; code de liaison (adresse, code) ;
    /// état de la session du compte (nom, ou aucune) ; session refusée par YouTube
    WebName(Result<String, String>),
    WebCode(Result<(String, String), String>),
    /// QR code de la page de liaison : côté (modules), modules ligne par ligne
    WebQr(usize, Vec<bool>),
    /// QR code de l'écran d'ajout de compte (google.com/device avec le code)
    LoginQr(usize, Vec<bool>),
    WebState(Option<String>),
    WebExpired(String),
    /// adresses basse définition de l'aperçu d'une carte
    PrevRes(String, net::Res),
    Stopped,
    Err(String),
    Info(yt::VInfo),
    Me(String, String),
    /// page Abonnements de l'appli TV (liste des chaînes + contenu de « Tous »)
    SubsPage(yt::SubsPage),
    /// contenu d'une chaîne de la liste : (jeton, rangées)
    /// contenu d'une chaîne de la page Abonnements, et son en-tête (UC…, @identifiant)
    SubTab(String, Vec<Row>, (String, String)),
    /// suggestions pour une saisie, résultats d'une recherche
    Suggest(String, Vec<String>),
    Search(String, Vec<Row>),
    /// recherche dans l'historique : jeton des résultats suivants (envoyé juste avant Search) ; résultats suivants
    SearchCont(String, String),
    SearchMore(String, Vec<Row>, String),
    /// page de la Bibliothèque (id, titre, rangées)
    /// page, titre, rangées, jeton de la suite (historique par jour)
    Page(String, String, Vec<Row>, String),
    /// suite de l'historique par jour : rangées à ajouter, jeton suivant
    PageMore(String, Vec<Row>, String),
    /// menu d'options d'une vidéo, playlists où l'enregistrer, message à afficher
    Menu(String, Vec<(usize, String, String, String)>),
    Pls(String, Vec<(String, String, bool)>, Vec<String>),
    /// notifications de la chaîne d'une vidéo : (vidéo, état « all|perso|none », choix (état, jeton))
    Notif(String, String, Vec<(String, String)>),
    /// motifs de signalement : (id, libellé, motifs secondaires (id, libellé))
    Reasons(Vec<(String, String, Vec<(String, String)>)>),
    Msg(String),
    /// avis refusé par le serveur : la carte masquée revient
    Unhide(String),
    /// planches de miniatures : (vidéo, largeur, hauteur, nombre, colonnes, lignes, intervalle ms, adresse)
    Sb(String, yt::Sb),
    /// pistes de sous-titres d'une vidéo (indice, langue, nom, automatiques), texte d'une piste
    CcList(String, Vec<(usize, String, String, bool)>),
    /// liste des sous-titres rafraîchie à l'ouverture du menu : seulement la liste, sans choix automatique
    CcRefresh(String, Vec<(usize, String, String, bool)>),
    CcText(String, usize, Vec<(i64, i64, String)>),
    /// segments SponsorBlock d'une vidéo : (début ms, fin ms, catégorie)
    Skip(String, Vec<(i64, i64, String)>),
    /// éléments de l'écran de fin d'une vidéo
    Endscreen(String, Vec<yt::Es>),
    /// recherche vocale (état, texte, niveau sonore)
    Voice(i32, String, f32),
    /// clavier TV : texte saisi ; fermé (true : Rechercher)
    ImeText(String),
    /// position du curseur dans la saisie au clavier de la TV
    ImeSel(usize),
    ImeDone(bool),
    /// test d'une adresse de serveur : (adresse testée, version du serveur ou raison de l'échec)
    SrvTest(String, Result<(String, bool, bool), String>),
    /// demande d'accès au serveur : (adresse, état, message)
    SrvAccess(String, String, String),
    /// commande du panneau d'administration du serveur (pilotage à distance), une ligne
    Remote(String),
    /// page d'administration du serveur (réponse de /v1/admin)
    Admin(Result<String, String>),
    /// SponsorBlock : vidéos vérifiées (catégorie si entièrement sponsorisée / en accès exclusif)
    SbFull(Vec<(String, Option<String>)>),
    /// chat d'un direct : vidéo, nouveaux messages (auteur, texte, montant d'un Super Chat)
    Chat(String, Vec<yt::ChatMsg>),
    /// accueil : jetons de suite des rangées (titre, jeton) ; ou suite reçue (titre, cartes, jeton suivant)
    HomeMore(Vec<(String, String)>, Option<(String, Vec<Item>)>),
    /// rubrique : jetons de suite des rangées (page, titre → jeton) ; suite reçue (page, titre, cartes, jeton suivant)
    PageToks(String, HashMap<String, String>),
    /// historique suspendu (bouton « Suspendre l'historique »)
    HistState(bool),
    /// compte sans abonnement
    SubsNone(bool),
    PageRowMore(String, String, Vec<Item>, String),
    /// chaînes de l'écran d'accueil d'Android TV à mettre à jour (voir jv::channels)
    Launcher(String),
    /// vidéo demandée par Android TV (« Continuer à regarder », notification)
    Open(String),
    /// nouvelles vidéos à annoncer (profil, [(vidéo, texte)])
    NewVids(String, Vec<(String, String)>),
    /// réglages du compte reçus du serveur (synchronisation, restauration) : profil, réglages, horodatage, message
    Prefs(String, Vec<(String, String)>, u64, Option<String>),
    /// mise à jour téléchargée, prête à installer (chemin, nom de version)
    Update(String, String),
    /// notes de la dernière version publiée ; recherche de mise à jour terminée (message)
    Changelog(String),
    UpdChecked(String),
    /// fil de Shorts : (vidéos, jeton de la suite, ajout à la liste)
    Shorts(Vec<String>, Option<String>, bool),
    /// suggestions de la vidéo : (vidéo, cartes, vidéo suivante)
    Next(String, Vec<Item>, Option<String>),
    /// fin du flux vidéo (lecture automatique de la suivante)
    Ended,
    /// lecture à relancer avec des adresses neuves (refus, fichier changé, flux abandonné)
    Recover,
    /// le décodeur vidéo refuse de démarrer (mémoire vidéo de la TV) : surface recréée, puis relance
    DecFail,
    Avatar(String, i32, i32, Vec<u8>),
    Comments(String, Vec<yt::Cmt>, Option<String>, bool),
    /// réponses à un commentaire : (id du commentaire, réponses)
    Replies(String, Vec<yt::Cmt>),
    Chan(yt::Chan),
}

#[derive(Clone, Default)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub ch: String,
    pub meta: String,
    pub dur: String,
    pub live: bool,
    pub ts: i64,
    pub short: bool,
    /// part déjà regardée (%), miniature à utiliser (playlist) ou couleurs (tuile de la Bibliothèque)
    pub pct: u8,
    pub th: String,
    /// position de reprise donnée par YouTube (s)
    pub start: u32,
    /// badges (« 4K », « Nouveau »), séparés par des virgules
    pub badges: String,
}

/// Toutes les rangées passées par split_push (recherche, chaînes).
pub fn split_rows(rows: Vec<Row>) -> Vec<Row> {
    let mut h = Vec::with_capacity(rows.len() * 2);
    for r in rows {
        // rangée sans titre (résultats de recherche) qui mêle Shorts et vidéos : Shorts (sans titre) puis vidéos
        if r.title.is_empty() {
            let (mut s, v): (Vec<Item>, Vec<Item>) = r.items.into_iter().partition(|x| x.short || x.badges.starts_with("REEL"));
            if s.is_empty() || v.is_empty() {
                s.extend(v);
                h.push(Row { title: String::new(), items: s });
            } else {
                for x in &mut s {
                    x.short = true;
                    if let Some(rest) = x.badges.strip_prefix("REEL") {
                        x.badges = rest.trim_start_matches(',').to_owned();
                    }
                }
                h.push(Row { title: String::new(), items: s });
                h.push(Row { title: "\u{6}".into(), items: v });
            }
        } else {
            split_push(&mut h, r);
        }
    }
    h
}

/// Grille (rangées sans titre : onglet de chaîne, sous-page de la Bibliothèque, À regarder plus tard…) : refaite
/// après les filtres de contenu (cartes retirées = trous dans les rangées faites par le serveur) : 3 par rangée,
/// 5 pour une grille de Shorts.
fn regroup(b: &str, rows: Vec<Row>) -> Vec<Row> {
    if b.starts_with("VL") || b == "FEhistory" || rows.is_empty() || rows.iter().any(|r| !r.title.is_empty()) {
        return rows;
    }
    let items: Vec<Item> = rows.into_iter().flat_map(|r| r.items).collect();
    let n = if !items.is_empty() && items.iter().all(|x| x.short) { 5 } else { 3 };
    items.chunks(n).map(|c| Row { title: String::new(), items: c.to_vec() }).collect()
}

/// Page dont les rangées séparent Shorts et vidéos : page du menu (pas une sous-page en grille, `i` = sa place dans
/// la pile), sauf l'Historique (rangées par jour), À regarder plus tard et les onglets « id~params ».
fn split_page(b: &str, i: Option<usize>) -> bool {
    i == Some(0) && b.starts_with("FE") && b != "FEhistory" && !b.contains('~')
}

/// À regarder plus tard : l'ordre d'ajout est gardé, les Shorts restent parmi les vidéos en cartes 16:9 (image
/// verticale au centre, logo Shorts : REEL) au lieu de cartes verticales qui casseraient la grille.
fn wl_reels(b: &str, rows: &mut [Row]) {
    if !b.starts_with("FEmy_youtube~cAc") {
        return;
    }
    for x in rows.iter_mut().flat_map(|r| r.items.iter_mut()).filter(|x| x.short) {
        x.short = false;
        x.badges = if x.badges.is_empty() { "REEL".into() } else { format!("REEL,{}", x.badges) };
    }
}

/// Dernière rangée d'une rubrique : la tuile « Actualiser » (recharge la page).
fn refresh_row() -> Row {
    Row { title: String::new(), items: vec![Item { id: "FErefresh".into(), ..Default::default() }] }
}

#[derive(Clone)]
pub struct Row {
    pub title: String,
    pub items: Vec<Item>,
}

/// Historique : ajoute le jour `r` (titre = jour, Shorts et vidéos mêlés dans l'ordre) en deux rangées, d'abord
/// tous ses Shorts (titrée du jour), puis toutes ses vidéos (sans titre ; titrée s'il n'y a pas de Shorts), et
/// complète le dernier jour s'il continue (page suivante). Renvoie l'indice d'une rangée insérée avant la fin.
pub fn hist_push(rows: &mut Vec<Row>, r: Row) -> Option<usize> {
    let (s, v): (Vec<Item>, Vec<Item>) = r.items.into_iter().partition(|x| x.short);
    let n = rows.len();
    let is_s = |x: &Row| !x.items.is_empty() && x.items.iter().all(|i| i.short);
    // rangées existantes du même jour : (Shorts, vidéos)
    let (mut si, mut vi) = (None, None);
    if n >= 2 && rows[n - 1].title.is_empty() && rows[n - 2].title == r.title {
        (si, vi) = (Some(n - 2), Some(n - 1));
    } else if n >= 1 && rows[n - 1].title == r.title && !r.title.is_empty() {
        if is_s(&rows[n - 1]) { si = Some(n - 1) } else { vi = Some(n - 1) }
    }
    let mut ins = None;
    if !s.is_empty() {
        match (si, vi) {
            (Some(i), _) => rows[i].items.extend(s),
            (None, Some(i)) => {
                rows[i].title.clear();
                rows.insert(i, Row { title: r.title.clone(), items: s });
                ins = Some(i);
                vi = Some(i + 1);
            }
            (None, None) => {
                rows.push(Row { title: r.title.clone(), items: s });
                si = Some(rows.len() - 1);
            }
        }
    }
    if !v.is_empty() {
        match vi {
            Some(i) => rows[i].items.extend(v),
            None => rows.push(Row { title: if si.is_some() { String::new() } else { r.title }, items: v }),
        }
    }
    ins
}

/// Rangée qui mêle Shorts et vidéos (Bibliothèque, Actualités, Sport…) : deux rangées, d'abord les Shorts
/// (cartes verticales, avec le titre), puis les vidéos juste dessous (titre « \u{6}titre », non affiché, rangée
/// rapprochée comme dans l'Historique). Les Shorts présentés en 16:9 (REEL) deviennent verticaux. Sert aussi à la
/// suite d'une rangée (défilement sans fin) : les cartes rejoignent leurs rangées.
pub fn split_push(rows: &mut Vec<Row>, r: Row) {
    let t = r.title.trim_start_matches('\u{6}').to_owned();
    let (mut s, v): (Vec<Item>, Vec<Item>) = r.items.into_iter().partition(|x| x.short || x.badges.starts_with("REEL"));
    for x in &mut s {
        x.short = true;
        // marque interne (Short en 16:9) : pas un badge à afficher sur la carte verticale
        if let Some(rest) = x.badges.strip_prefix("REEL") {
            x.badges = rest.trim_start_matches(',').to_owned();
        }
    }
    let vt = format!("\u{6}{t}");
    let all_s = |x: &Row| !x.items.is_empty() && x.items.iter().all(|i| i.short);
    let si = rows.iter().position(|x| x.title == t && all_s(x));
    let mut vi = rows.iter().position(|x| x.title == vt || (x.title == t && !all_s(x)));
    // titre vide ou rangée sans mélange (nouvelle) : telle quelle
    if t.is_empty() || (si.is_none() && vi.is_none() && (s.is_empty() || v.is_empty())) {
        let mut r = Row { title: t, items: s };
        r.items.extend(v);
        match rows.iter_mut().find(|x| !x.title.is_empty() && x.title == r.title) {
            Some(x) => x.items.extend(r.items),
            None => rows.push(r),
        }
        return;
    }
    if !s.is_empty() {
        match (si, vi) {
            (Some(i), _) => rows[i].items.extend(s),
            (None, Some(i)) => {
                rows[i].title = vt.clone();
                rows.insert(i, Row { title: t.clone(), items: s });
                vi = Some(i + 1);
            }
            (None, None) => rows.push(Row { title: t.clone(), items: s }),
        }
    }
    let si = rows.iter().position(|x| x.title == t && all_s(x));
    if !v.is_empty() {
        match vi {
            Some(i) => rows[i].items.extend(v),
            None => match si {
                Some(i) => rows.insert(i + 1, Row { title: vt, items: v }),
                None => rows.push(Row { title: t, items: v }),
            },
        }
    }
}

#[derive(Clone)]
pub struct Cfg {
    /// dossier de l'appli et identifiant d'origine de la TV ; chaque compte a son identifiant (profil)
    pub base: String,
    pub dev0: String,
    pub files: String,
    pub srv: String,
    /// premier lancement : écran d'accueil (choix du serveur) avant tout le reste
    pub onb: bool,
    pub dev: String,
    pub auto: Option<String>,
    pub caps: String,
}

/// Serveur proposé à l'écran d'accueil (nom publié en mDNS par le serveur du home lab).
pub const SRV_DEFAULT: &str = "ultimate-agent-tube.local";

static TX: OnceLock<Mutex<Sender<Ev>>> = OnceLock::new();
/// 0 = connexion/chargement, 1 = navigation, 2 = lecture
pub static SCREEN: AtomicU8 = AtomicU8::new(0);
/// Retour quitte l'appli (connexion, ou menu de gauche sélectionné) : lu par le thread Java.
pub static BACK_EXITS: AtomicBool = AtomicBool::new(true);

pub fn send(e: Ev) {
    if let Some(t) = TX.get() {
        let _ = t.lock().unwrap().send(e);
    }
}

/// Profils de la TV (un identifiant serveur par compte), le dernier utilisé en premier (comme l'appli TV : ordre
/// de connexion ; un compte ajouté, sur lequel on est connecté, est donc à gauche).
pub fn profiles(c: &Cfg) -> Vec<String> {
    let v: Vec<String> = std::fs::read_to_string(format!("{}/profiles.txt", c.base))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric()))
        .collect();
    if v.is_empty() { vec![c.dev0.clone()] } else { v }
}

pub fn save_profiles(c: &Cfg, v: &[String]) {
    let _ = std::fs::write(format!("{}/profiles.txt", c.base), v.join("\n"));
}

/// Compte utilisé en dernier (sinon le premier).
pub fn current_profile(c: &Cfg) -> String {
    let v = profiles(c);
    std::fs::read_to_string(format!("{}/current.txt", c.base)).ok().map(|s| s.trim().to_owned()).filter(|d| v.contains(d)).unwrap_or_else(|| v[0].clone())
}

/// Nouveau compte courant (l'ancien est gardé : retour en cas d'abandon de l'ajout d'un compte).
pub fn set_current(c: &Cfg, dev: &str) {
    let old = std::fs::read_to_string(format!("{}/current.txt", c.base)).unwrap_or_default();
    if old.trim() != dev {
        let _ = std::fs::write(format!("{}/previous.txt", c.base), old.trim());
    }
    let _ = std::fs::write(format!("{}/current.txt", c.base), dev);
}

/// Compte par défaut (Paramètres > Compte et historique) : ouvert directement au démarrage, sans « Qui regarde ? ».
/// Ignoré s'il n'est plus sur la TV, n'est pas connecté ou est verrouillé (code demandé).
pub fn default_profile(c: &Cfg) -> Option<String> {
    let d = std::fs::read_to_string(format!("{}/default.txt", c.base)).ok()?.trim().to_owned();
    (!d.is_empty() && profiles(c).contains(&d) && prof_me(c, &d).is_some() && !prof_locked(c, &d)).then_some(d)
}

/// Choix du compte par défaut (vide : désactivé, « Qui regarde ? » comme avant).
pub fn set_default_profile(c: &Cfg, dev: &str) {
    let f = format!("{}/default.txt", c.base);
    let _ = if dev.is_empty() { std::fs::remove_file(f) } else { std::fs::write(f, dev) };
}

/// Compte courant avant le dernier changement.
pub fn previous_profile(c: &Cfg) -> Option<String> {
    let v = profiles(c);
    std::fs::read_to_string(format!("{}/previous.txt", c.base)).ok().map(|s| s.trim().to_owned()).filter(|d| v.contains(d))
}

/// Informations d'un profil (cache me.txt) : chaîne, nom, @identifiant, e-mail.
pub fn prof_info(c: &Cfg, dev: &str) -> Option<(String, String, String, String)> {
    let s = std::fs::read_to_string(format!("{}/me.txt", prof_cfg(c, dev).files)).ok()?;
    let g = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_owned();
    if g("c ").is_empty() { None } else { Some((g("c "), g("n "), g("h "), g("e "))) }
}

/// Code de verrouillage d'un profil (empreinte, jamais le code lui-même).
pub fn pin_hash(dev: &str, pin: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in format!("ust:{dev}:{pin}").bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Reconnexion en cours par « Besoin d'aide ? » : profil verrouillé, sa chaîne, son nom, écran d'origine
/// (« Qui regarde ? » du démarrage ou du menu).
pub fn read_unlock(c: &Cfg) -> Option<(String, String, String, bool)> {
    let s = std::fs::read_to_string(format!("{}/unlock.txt", c.base)).ok()?;
    let f: Vec<&str> = s.trim_end().split('\t').collect();
    (f.len() == 4).then(|| (f[0].to_owned(), f[1].to_owned(), f[2].to_owned(), f[3] == "1"))
}

pub fn prof_locked(c: &Cfg, dev: &str) -> bool {
    std::fs::read_to_string(format!("{}/lock.txt", prof_cfg(c, dev).files)).is_ok_and(|s| s.trim().len() == 16)
}

pub fn pin_ok(c: &Cfg, dev: &str, pin: &str) -> bool {
    std::fs::read_to_string(format!("{}/lock.txt", prof_cfg(c, dev).files)).is_ok_and(|s| s.trim() == pin_hash(dev, pin))
}

pub fn set_pin(c: &Cfg, dev: &str, pin: Option<&str>) {
    let f = format!("{}/lock.txt", prof_cfg(c, dev).files);
    match pin {
        Some(p) => {
            let _ = std::fs::write(f, pin_hash(dev, p));
        }
        None => {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// Configuration d'un profil : son identifiant et son dossier (le profil d'origine garde le dossier de l'appli).
pub fn prof_cfg(c: &Cfg, dev: &str) -> Cfg {
    let files = if dev == c.dev0 { c.base.clone() } else { format!("{}/p_{dev}", c.base) };
    let _ = std::fs::create_dir_all(&files);
    Cfg { files, dev: dev.to_owned(), auto: None, ..c.clone() }
}

/// Nom et chaîne d'un profil, d'après son cache (me.txt).
pub fn prof_me(c: &Cfg, dev: &str) -> Option<(String, String)> {
    let s = std::fs::read_to_string(format!("{}/me.txt", prof_cfg(c, dev).files)).ok()?;
    let g = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_owned();
    if g("c ").is_empty() { None } else { Some((g("c "), g("n "))) }
}

/// Génération du fil de démarrage : un changement de compte arrête l'ancien.
pub static BOOT_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn bsend(bg: u64, e: Ev) {
    if BOOT_GEN.load(Relaxed) == bg {
        send(e);
    }
}

pub fn spawn_boot(c: Cfg, bg: u64) {
    yt::remote_start(&c);
    thread::Builder::new().name("boot".into()).spawn(move || boot(c, bg)).unwrap();
}

pub fn start(c: Cfg) {
    if TX.get().is_some() {
        return;
    }
    // compte utilisé en dernier
    // première fois avec l'ordre d'ajout (avant : le dernier utilisé en premier) : le compte d'origine de la TV
    // revient en tête, les comptes ajoutés après lui
    if !std::path::Path::new(&format!("{}/current.txt", c.base)).exists() {
        let mut v = profiles(&c);
        let cur = v[0].clone();
        if let Some(i) = v.iter().position(|d| *d == c.dev0) {
            let d = v.remove(i);
            v.insert(0, d);
        }
        save_profiles(&c, &v);
        set_current(&c, &cur);
    }
    // compte par défaut choisi dans les Paramètres : il est ouvert directement
    let cur = match default_profile(&c) {
        Some(d) => {
            set_current(&c, &d);
            d
        }
        None => current_profile(&c),
    };
    let c = Cfg { auto: c.auto.clone(), ..prof_cfg(&c, &cur) };
    let (tx, rx) = channel();
    let _ = TX.set(Mutex::new(tx));
    let c2 = c.clone();
    let onb = c.onb;
    thread::Builder::new().name("ui".into()).spawn(move || run(c, rx)).unwrap();
    // écran d'accueil : rien ne part vers un serveur pas encore choisi
    if !onb {
        spawn_boot(c2, 0);
        crate::cast::start();
    }
}

/// Horloge en millisecondes (animations sans état : roue de chargement, squelettes).
fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn age(ts: i64) -> String {
    let d = (now_unix() - ts).max(0);
    match d {
        0..3600 => format!("il y a {} min", (d / 60).max(1)),
        3600..86400 => format!("il y a {} h", d / 3600),
        86400..2_592_000 => format!("il y a {} j", d / 86400),
        2_592_000..31_536_000 => format!("il y a {} mois", d / 2_592_000),
        _ => {
            let y = d / 31_536_000;
            // l'appli TV abrège les années : « il y a 1 a »
            format!("il y a {y} a")
        }
    }
}

fn views(v: u64) -> String {
    match v {
        0..1000 => format!("{v} vues"),
        1000..1_000_000 => format!("{:.1} k vues", v as f64 / 1e3).replace(".0 ", " ").replace('.', ","),
        _ => format!("{:.1} M de vues", v as f64 / 1e6).replace(".0 ", " ").replace('.', ","),
    }
}

fn hms(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn parse_subs(s: &str) -> Vec<Item> {
    s.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            if f.next()? != "f" {
                return None;
            }
            let (id, ts, vw, ch) = (f.next()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?);
            let title = f.next().unwrap_or("").into();
            let short = f.next() == Some("1");
            let pct = f.next().and_then(|p| p.parse().ok()).unwrap_or(0);
            Some(Item { id: id.into(), ts, ch: ch.into(), meta: format!("{} • {}", views(vw), age(ts)), title, short, pct, ..Default::default() })
        })
        .collect()
}

/// Jetons de suite des rangées de l'accueil (« S » après les cartes d'une rangée), par titre de rangée.
fn parse_home_more(s: &str) -> Vec<(String, String)> {
    let mut title = String::new();
    let mut v = Vec::new();
    for l in s.lines() {
        if let Some(t) = l.strip_prefix("s\t") {
            title = t.to_owned();
        } else if let Some(c) = l.strip_prefix("S\t") {
            v.push((title.clone(), c.to_owned()));
        }
    }
    v
}

/// « n TAB titre TAB texte » : accueil sans vidéos (compte neuf), message de YouTube.
fn parse_nudge(s: &str) -> Option<(String, String)> {
    s.lines().find_map(|l| l.strip_prefix("n\t")).map(|l| {
        let (t, d) = l.split_once('\t').unwrap_or((l, ""));
        (t.to_owned(), d.to_owned())
    })
}

fn parse_home(s: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for l in s.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        match f.first() {
            Some(&"s") => rows.push(Row { title: f.get(1).unwrap_or(&"").to_string(), items: vec![] }),
            Some(&"h") if f.len() >= 7 => {
                if let Some(r) = rows.last_mut() {
                    r.items.push(Item { id: f[1].into(), dur: f[2].into(), live: f[3] == "1", ch: f[4].into(), meta: f[5].into(), title: f[6].into(), ts: 0, short: f.get(10) == Some(&"1"), pct: f.get(7).and_then(|p| p.parse().ok()).unwrap_or(0), th: f.get(11).unwrap_or(&"").to_string(), start: f.get(8).and_then(|p| p.parse().ok()).unwrap_or(0), badges: f.get(9).unwrap_or(&"").to_string() });
                }
            }
            _ => {}
        }
    }
    rows.retain(|r| !r.items.is_empty());
    rows
}

/// Abonnements regroupés par ancienneté, en rangées comme l'appli TV ; les Shorts à part, en dernier.
fn subs_rows(v: &[Item]) -> Vec<Row> {
    let now = now_unix();
    let mut rows: Vec<Row> = ["Aujourd'hui", "Hier", "Cette semaine", "Plus ancien", "Shorts"].iter().map(|t| Row { title: t.to_string(), items: vec![] }).collect();
    for it in v {
        let d = now - it.ts;
        let k = if it.short { 4 } else if d < 86400 { 0 } else if d < 2 * 86400 { 1 } else if d < 7 * 86400 { 2 } else { 3 };
        rows[k].items.push(it.clone());
    }
    rows.retain(|r| !r.items.is_empty());
    rows
}

/// Caches disque (affichage immédiat), connexion, puis rafraîchissements depuis le serveur.
fn boot(c: Cfg, bg: u64) {
    // clé secrète de la TV (droits d'administrateur), réglages du compte synchronisés, nouvelles vidéos
    net::ensure_key(&c.base, &c.srv);
    yt::pull_prefs(&c, false);
    yt::new_vids_loop(&c, bg);
    let alive = || BOOT_GEN.load(Relaxed) == bg;
    let send = |e: Ev| bsend(bg, e);
    let (fs, fh) = (format!("{}/feed.txt", c.files), format!("{}/home.txt", c.files));
    let fp = format!("{}/subspage.txt", c.files);
    if let Ok(s) = std::fs::read_to_string(&fp) {
        send(Ev::SubsPage(yt::parse_subs_page(&s)));
    }
    if let Ok(s) = std::fs::read_to_string(&fh) {
        send(Ev::HomeNudge(parse_nudge(&s)));
        send(Ev::Home(parse_home(&s), false));
    }
    if let Ok(s) = std::fs::read_to_string(&fs) {
        let v = parse_subs(&s);
        crate::l!("fil en cache disque : {} vidéos ({} ms)", v.len(), ms());
        send(Ev::Subs(v, false));
    }
    let fm = format!("{}/me.txt", c.files);
    let me = |s: &str| {
        let g = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_owned();
        if !g("c ").is_empty() {
            send(Ev::Me(g("c "), g("n ")));
        }
    };
    if let Ok(s) = std::fs::read_to_string(&fm) {
        me(&s);
    }
    let st = |p: &str| net::http(&c.srv, &format!("{p}?dev={}", c.dev)).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    loop {
        match st("/v1/login/status") {
            Some(s) if s.starts_with("s ok") => {
                if let Some(s) = st("/v1/me").filter(|s| s.starts_with("c ")) {
                    let _ = std::fs::write(&fm, s.as_bytes());
                    me(&s);
                }
                break;
            }
            Some(s) if s.starts_with("s pending") => {
                let _ = std::fs::remove_file(&fs);
                let _ = std::fs::remove_file(&fh);
                let mut w = s.split_whitespace().skip(2);
                if let (Some(code), Some(url)) = (w.next(), w.next()) {
                    send(Ev::Login(code.into(), url.into()));
                }
            }
            Some(s) => {
                let _ = std::fs::remove_file(&fs);
                let _ = std::fs::remove_file(&fh);
                // échec de la connexion (code validé mais compte refusé…) : la raison est affichée, puis nouveau code
                if let Some(e) = s.strip_prefix("s fail ") {
                    send(Ev::Err(format!("Connexion du compte impossible : {}", e.trim())));
                }
                if let Some(s) = st("/v1/login/start") {
                    let g = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_owned();
                    send(Ev::Login(g("c "), g("u ")));
                }
            }
            None => send(Ev::Err(format!("serveur {} injoignable", c.srv))),
        }
        thread::sleep(Duration::from_secs(3));
        if !alive() {
            return;
        }
    }
    let mut offered = 0i64;
    let mut launch_n = 0u32;
    loop {
        if !alive() {
            return;
        }
        check_update(&c, &mut offered);
        // fresh : la progression des vidéos (regardées ailleurs) doit être à jour
        match net::http(&c.srv, &format!("/v1/home?dev={}&fresh=1", c.dev)) {
            Ok(b) => {
                let s = String::from_utf8_lossy(&b);
                let _ = std::fs::write(&fh, s.as_bytes());
                send(Ev::HomeMore(parse_home_more(&s), None));
                send(Ev::HomeNudge(parse_nudge(&s)));
                send(Ev::Home(parse_home(&s), true));
            }
            Err(e) => send(Ev::HomeErr(e)),
        }
        let mut sp_ok = false;
        // invité (identifiant « g… ») : pas d'abonnements, YouTube refuserait (401) ; rien à demander
        let guest = c.dev.starts_with('g');
        if guest {
        } else if let Ok(b) = net::http(&c.srv, &format!("/v1/subspage?dev={}", c.dev)) {
            let s = String::from_utf8_lossy(&b);
            if s.starts_with("c\t") {
                sp_ok = true;
                let _ = std::fs::write(&fp, s.as_bytes());
                send(Ev::SubsPage(yt::parse_subs_page(&s)));
            }
        }
        if guest {
        } else if let Ok(b) = net::http(&c.srv, &format!("/v1/subs?dev={}&n=200", c.dev)) {
            let s = String::from_utf8_lossy(&b);
            // aucun abonnement : pas de page Abonnements et fil vide (message au lieu du squelette)
            send(Ev::SubsNone(!sp_ok && parse_subs(&s).is_empty()));
            if s.starts_with('f') {
                let _ = std::fs::write(&fs, s.as_bytes());
                send(Ev::Subs(parse_subs(&s), true));
            }
        }
        // chaînes de l'écran d'accueil d'Android TV : toutes les 30 minutes (la première fois après 5 minutes)
        if launch_n % 6 == 1 {
            launcher(&c, &fh);
        }
        launch_n += 1;
        for _ in 0..300 {
            thread::sleep(Duration::from_secs(1));
            if !alive() {
                return;
            }
        }
    }
}

/// Chaînes de l'écran d'accueil d'Android TV, comme les listes de YouTube : Recommandations (accueil),
/// Abonnements, Shorts, rubriques, Bibliothèque, Historique (15 vidéos chacune). « Continuer à regarder » est
/// envoyée à part (vidéos commencées sur cette TV).
fn launcher(c: &Cfg, fh: &str) {
    fn ms(d: &str) -> u64 {
        d.split(':').try_fold(0u64, |a, x| x.trim().parse::<u64>().ok().map(|v| a * 60 + v)).unwrap_or(0) * 1000
    }
    let mut o = String::new();
    let mut add = |key: &str, name: &str, items: &mut dyn Iterator<Item = (String, String, u64)>| {
        let v: Vec<(String, String, u64)> = items.filter(|x| x.0.len() == 11).take(15).collect();
        if v.is_empty() {
            return;
        }
        o.push_str(&format!("#{key}\t{name}\n"));
        for (id, t, d) in v {
            o.push_str(&format!("{id}\t{}\t{d}\t0\n", t.replace(['\t', '\n'], " ")));
        }
    };
    let rows = |rows: &[Row]| -> Vec<(String, String, u64)> {
        let mut seen = HashSet::new();
        rows.iter().flat_map(|r| r.items.iter()).filter(|x| seen.insert(x.id.clone())).map(|x| (x.id.clone(), x.title.clone(), ms(&x.dur))).collect()
    };
    if let Ok(s) = std::fs::read_to_string(fh) {
        add("home", "Recommandations", &mut rows(&parse_home(&s)).into_iter());
    }
    // invité : pas d'abonnements, de Bibliothèque, d'historique ni de liste « À regarder plus tard » (401)
    let guest = c.dev.starts_with('g');
    if guest {
    } else if let Ok(b) = net::http(&c.srv, &format!("/v1/subs?dev={}&n=30", c.dev)) {
        let v = parse_subs(&String::from_utf8_lossy(&b));
        add("subs", "Abonnements", &mut v.into_iter().filter(|x| !x.short).map(|x| (x.id, x.title, ms(&x.dur))));
    }
    if let Ok(b) = net::http(&c.srv, &format!("/v1/shorts?x=1&dev={}", c.dev)) {
        let s = String::from_utf8_lossy(&b).into_owned();
        add("shorts", "Shorts", &mut s.lines().filter_map(|l| l.strip_prefix("v ")).map(|id| (id.to_owned(), "Short".to_owned(), 0)));
    }
    for (key, name, b) in [
        ("live", "En direct", "FEtopics_live"),
        ("gaming", "Jeux vidéo", "FEtopics_gaming"),
        ("music", "Musique", "FEtopics_music"),
        ("news", "Actualités", "FEtopics_news"),
        ("sports", "Sport", "FEtopics_sports"),
        ("podcasts", "Podcasts", "FEtopics_podcasts"),
        ("lib", "Bibliothèque", "FElibrary"),
        ("hist", "Historique", "FEhistory"),
        ("wl", "À regarder plus tard", WL_PAGE),
    ] {
        if guest && matches!(key, "lib" | "hist" | "wl") {
            continue;
        }
        if let Ok(x) = net::http(&c.srv, &format!("/v1/browse?b={b}&dev={}", c.dev)) {
            add(key, name, &mut rows(&yt::parse_rows(&String::from_utf8_lossy(&x))).into_iter());
        }
    }
    if !o.is_empty() {
        send(Ev::Launcher(o));
    }
}

/// Mise à jour publiée sur le serveur (version plus récente que celle installée) : téléchargée puis proposée.
fn check_update(c: &Cfg, offered: &mut i64) {
    let Ok(b) = net::http(&c.srv, "/v1/app/version") else { return };
    let s = String::from_utf8_lossy(&b);
    let mut f = s.split_whitespace();
    let (Some(vc), name) = (f.next().and_then(|v| v.parse::<i64>().ok()), f.next().unwrap_or("").to_owned()) else { return };
    let mine = crate::jv::ver();
    if vc <= mine {
        // déjà à jour : le fichier de la mise à jour précédente ne sert plus
        let _ = std::fs::remove_file(format!("{}/update.apk", c.files));
        return;
    }
    if vc == *offered {
        return;
    }
    crate::l!("mise à jour disponible : {name} ({vc}, installée {mine})");
    let Ok(apk) = net::http(&c.srv, "/v1/app/apk") else { return };
    if apk.len() < 100_000 || &apk[..2] != b"PK" {
        crate::l!("mise à jour : fichier invalide ({} o)", apk.len());
        return;
    }
    let path = format!("{}/update.apk", c.files);
    if std::fs::write(&path, &apk).is_ok() {
        *offered = vc;
        send(Ev::Update(path, name));
    }
}

/// Largeur des miniatures demandées (réglage « Qualité des miniatures »).
pub static THUMB_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(640);
/// Débit mesuré des miniatures (Ko/s) : qualité « Auto ».
pub static THUMB_KBS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Miniatures 640x360 (le serveur réduit hq720) décodées en RVB hors du thread UI.
fn thumbs(srv: String, rx: Arc<Mutex<Receiver<String>>>) {
    loop {
        let Ok(id) = rx.lock().unwrap().recv() else { return };
        let path = match id.strip_prefix("s/") {
            Some(v) => format!("/v1/thumb?id={v}&s=1"),
            // couverture propre d'une playlist (adresse de l'image) : réduite par le serveur
            None if id.starts_with("https://") => format!("/v1/img?u={}&w=640&h=360", id.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()),
            // qualité des miniatures (réglage) : 480 légère, 640 normale, 960 nette
            None => format!("/v1/thumb?id={id}&w={}", THUMB_W.load(std::sync::atomic::Ordering::Relaxed)),
        };
        let t0 = Instant::now();
        let Ok(b) = net::http(&srv, &path) else {
            send(Ev::ThumbFail(id));
            continue;
        };
        // débit des miniatures (Ko/s, moyenne glissante) : qualité « Auto »
        let kbs = (b.len() as f64 / 1024.0) / t0.elapsed().as_secs_f64().max(0.005);
        let old = THUMB_KBS.load(std::sync::atomic::Ordering::Relaxed) as f64;
        let new = if old == 0.0 { kbs } else { old * 0.8 + kbs * 0.2 };
        THUMB_KBS.store(new as u32, std::sync::atomic::Ordering::Relaxed);
        // décodée en RVBA (ici, hors du thread de l'interface) : le GPU la prend telle quelle, sans conversion du
        // pilote à son premier affichage (trames lentes quand plusieurs miniatures arrivaient)
        let o = zune_jpeg::zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(zune_jpeg::zune_core::colorspace::ColorSpace::RGBA);
        let mut d = zune_jpeg::JpegDecoder::new_with_options(&b, o);
        let (Ok(px), Some(i)) = (d.decode(), d.info()) else {
            send(Ev::ThumbFail(id));
            continue;
        };
        if px.len() < i.width as usize * i.height as usize * 4 {
            send(Ev::ThumbFail(id));
            continue;
        }
        send(Ev::Thumb(id, i.width as i32, i.height as i32, px));
    }
}

// ---- mise en page (écran 1920x1080, mesures relevées sur l'appli YouTube TV) ----
const X0: f32 = 156.0; // bord gauche du contenu
const CW: f32 = 720.0; // carte
const CH: f32 = 405.0;
const GAP: f32 = 36.0;
const TY: f32 = 206.0; // ligne de base du titre de la rangée sélectionnée
const PITCH: f32 = 722.0; // d'une rangée à la suivante
const RAD: f32 = 13.0;
/// cartes des rangées non sélectionnées : 528 px au lieu de 720 (appli TV)
const SMALL: f32 = 528.0 / 720.0;
/// blanc de l'appli TV (bordure de sélection, titres) : #F1F1F1
const FOC: Rgba = [0.945, 0.945, 0.945, 1.0];
const RAIL_SHIFT: f32 = 378.0; // décalage du contenu quand le menu est déplié
const TAU: f32 = 0.065; // constante de temps des animations (s) : ~90 % du trajet en 150 ms

const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const BLACK: Rgba = [0.0, 0.0, 0.0, 1.0];
const TXT: Rgba = [0.67, 0.67, 0.67, 1.0];
const DIM: Rgba = [0.667, 0.667, 0.667, 1.0];
const BG: Rgba = [0.059, 0.059, 0.059, 1.0];
const CARD: Rgba = [0.15, 0.15, 0.15, 1.0];
const RED: Rgba = [0.8, 0.0, 0.0, 1.0];

/// Menu de gauche (appli TV) : replié, icônes à y = 232 + 78·i (Paramètres en bas, à 984) ;
/// déplié, les entrées remontent (194 + 78·i) avec un séparateur de 38 px après Bibliothèque.
const RAIL: [(&str, u32); 16] = [
    ("Rechercher", ic::SEARCH),
    ("Accueil", ic::HOME),
    ("Shorts", ic::SHORTS),
    ("Abonnements", ic::SUBSCRIPTIONS),
    ("Bibliothèque", ic::BOOKMARK),
    ("Jeux vidéo", ic::SPORTS_ESPORTS),
    ("Podcasts", ic::PODCASTS),
    ("En direct", ic::SENSORS),
    ("Musique", ic::ALBUM),
    ("Actualités", ic::NEWSPAPER),
    ("Sport", ic::TROPHY),
    ("Historique", ic::HISTORY),
    ("À regarder plus tard", ic::WATCH_LATER),
    ("Playlists", ic::PLAYLIST_PLAY),
    ("Paramètres", ic::SETTINGS),
    ("Mise à jour", ic::SYSTEM_UPDATE),
];
const R_HOME: usize = 1;
const R_SUBS: usize = 3;
const R_LIB: usize = 4;
/// Historique (page FEhistory) et Paramètres (toujours en dernier)
const R_HIST: usize = 11;
/// À regarder plus tard et Playlists : comme dans la Bibliothèque, mais en rubriques à part (un clic de moins)
const R_WL: usize = 12;
const R_PL: usize = 13;
/// page « À regarder plus tard » (case de la Bibliothèque : FEmy_youtube et ses paramètres)
const WL_PAGE: &str = "FEmy_youtube~cAc%3D~%C3%80%20regarder%20plus%20tard";
const R_SET: usize = 14;
/// Mise à jour : toujours affichée, juste au-dessus de Paramètres (en bas)
const R_UPD: usize = 15;

/// Page InnerTube d'une section du menu (Bibliothèque, Historique, rubriques).
fn sec_browse(id: usize) -> Option<&'static str> {
    match id {
        R_LIB => Some("FElibrary"),
        R_HIST => Some("FEhistory"),
        R_WL => Some(WL_PAGE),
        R_PL => Some("FEplaylist_aggregation"),
        5..=10 => Some(["FEtopics_gaming", "FEtopics_podcasts", "FEtopics_live", "FEtopics_music", "FEtopics_news", "FEtopics_sports"][id - 5]),
        _ => None,
    }
}

/// Sections qui demandent un compte Google (YouTube répond 401 en invité) : ni affichées ni préchargées en invité.
fn account_only(id: usize) -> bool {
    matches!(id, R_SUBS | R_LIB | R_HIST | R_WL | R_PL)
}

/// Sections « principales » (au-dessus du séparateur) : Rechercher, Accueil, Shorts, Abonnements, Bibliothèque, Historique.
fn sec_main(id: usize) -> bool {
    id <= R_LIB || sec_own(id)
}

/// Rubriques propres à cette appli (Historique, À regarder plus tard, Playlists) : peuvent suivre les rubriques
/// de YouTube sans retirer le séparateur.
fn sec_own(id: usize) -> bool {
    matches!(id, R_HIST | R_WL | R_PL)
}
/// Entrée `i` sur `n` affichées (la dernière, Paramètres, en bas quand le menu est replié), séparateur après `sep`.
/// Replié, la liste montre 8 entrées à partir de `w0` (elle défile pour garder la rubrique ouverte visible).
fn rail_y(i: usize, n: usize, sep: Option<usize>, t: f32, w0: usize) -> f32 {
    // replié : Paramètres en bas, Mise à jour juste au-dessus
    let folded = if i + 1 == n { 984.0 } else if i + 2 == n { 906.0 } else { 232.0 + 78.0 * (i as f32 - w0 as f32) };
    // déplié : Mise à jour et Paramètres (les deux derniers, collés) un peu à l'écart de la dernière rubrique
    let open = 194.0 + 78.0 * i as f32 + if sep.is_some_and(|s| i > s) { 38.0 } else { 0.0 } + if i + 2 >= n { 40.0 } else { 0.0 };
    folded + (open - folded) * t
}

/// Séparateur de l'appli TV (après Bibliothèque) : seulement si les rubriques suivent toutes les sections principales.
fn rail_sep(o: &[usize]) -> Option<usize> {
    let body = &o[..o.len().saturating_sub(2)];
    let s = body.iter().position(|x| !sec_main(*x))?;
    // Historique (propre à cette appli) peut suivre les rubriques sans retirer le séparateur
    (s > 0 && body[s..].iter().all(|x| !sec_main(*x) || sec_own(*x))).then(|| s - 1)
}

/// Clés des sections du menu (indices de RAIL ; Paramètres reste toujours en bas).
const SEC_KEYS: [&str; 14] = ["search", "home", "shorts", "subs", "lib", "gaming", "podcasts", "live", "music", "news", "sports", "history", "wl", "playlists"];

/// Valeur animée : rattrape sa cible de façon amortie (sortie douce, comme l'appli TV).
#[derive(Clone, Copy, Default)]
struct Anim {
    v: f32,
    to: f32,
}

impl Anim {
    fn set(&mut self, to: f32) {
        self.to = to;
    }
    fn snap(&mut self, to: f32) {
        self.v = to;
        self.to = to;
    }
    /// Avance d'un pas ; true tant que l'animation n'est pas finie.
    fn step(&mut self, dt: f32, eps: f32) -> bool {
        if self.v == self.to {
            return false;
        }
        self.v += (self.to - self.v) * (1.0 - (-dt / TAU).exp());
        if (self.to - self.v).abs() < eps {
            self.v = self.to;
            return false;
        }
        true
    }
}

/// Fond de sélection qui glisse d'un élément à l'autre (comme celui du menu), animé pendant le dessin :
/// rectangle (x, y, l, h) qui rejoint sa cible ; posé sans glisser quand `key` change (autre groupe, autre liste)
/// ou après un moment sans être dessiné (commandes réaffichées).
/// Numéro de la trame dessinée (glissements : affiché à la trame précédente ou non).
pub(crate) static FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Default)]
pub(crate) struct Glide {
    frame: std::cell::Cell<u64>,
    r: std::cell::Cell<[f32; 4]>,
    key: std::cell::Cell<u64>,
    at: std::cell::Cell<Option<Instant>>,
    moving: std::cell::Cell<bool>,
}

impl Glide {
    pub(crate) fn get(&self, key: u64, to: [f32; 4]) -> [f32; 4] {
        self.get_from(key, None, to)
    }

    /// Comme `get`, mais une sélection qui apparaît part de `from` (autre colonne…) au lieu de se poser.
    pub(crate) fn get_from(&self, key: u64, from: Option<[f32; 4]>, to: [f32; 4]) -> [f32; 4] {
        let now = Instant::now();
        let dt = self.at.get().map(|t| now.duration_since(t).as_secs_f32());
        self.at.set(Some(now));
        // absent de la trame précédente (élément masqué, autre page) : posé. Une page immobile n'est pas
        // redessinée : la dernière trame peut dater de plusieurs secondes, la sélection y était, elle glisse.
        // Premier pas borné à une trame (sinon un saut puis la fin du trajet).
        let f = FRAME.load(std::sync::atomic::Ordering::Relaxed);
        let prev = self.frame.replace(f);
        if self.key.get() != key || dt.is_none() || (prev + 1 != f && prev != f) {
            self.key.set(key);
            match from {
                Some(f) => {
                    self.r.set(f);
                    self.moving.set(true);
                    return f;
                }
                None => {
                    self.r.set(to);
                    self.moving.set(false);
                    return to;
                }
            }
        }
        let k = 1.0 - (-dt.unwrap_or(0.0).min(1.0 / 40.0) / TAU).exp();
        let mut r = self.r.get();
        let mut far = false;
        for i in 0..4 {
            r[i] += (to[i] - r[i]) * k;
            far |= (to[i] - r[i]).abs() > 0.4;
        }
        if !far {
            r = to;
        }
        self.r.set(r);
        self.moving.set(far);
        r
    }
    /// Plus de sélection : la prochaine se pose sans glisser.
    pub(crate) fn reset(&self) {
        self.key.set(u64::MAX);
    }
    /// Glissement en cours (et dessiné il y a peu : rien ne tourne à vide quand l'élément est masqué).
    fn busy(&self) -> bool {
        self.moving.get() && self.at.get().is_some_and(|t| t.elapsed() < Duration::from_millis(200))
    }
}

struct Playing {
    title: String,
    meta: String,
    dur: i64,
    live: bool,
    /// direct : durée d'un segment et fenêtre de retour en arrière (ms, 0 = pas de DVR)
    seg: i64,
    dvr: i64,
    at: Option<(usize, usize)>, // (rangée, carte) d'où vient la vidéo : précédente / suivante
}

struct St {
    c: Cfg,
    login: Option<(String, String)>,
    toast: Option<(String, Instant)>,
    home: Vec<Row>,
    subs: Vec<Row>,
    home_err: Option<String>,
    tab: usize, // 0 accueil, 1 abonnements
    rail: bool,
    ri: usize,
    r: usize,
    cols: Vec<usize>,
    // animations : rangée (en rangées), carte de chaque rangée (en cartes), menu (0..1), commandes (0..1)
    ay: Anim,
    ax: Vec<Anim>,
    arail: Anim,
    /// menu de gauche : position (y) du fond de l'entrée sélectionnée, qui glisse d'une entrée à l'autre
    arsel: Anim,
    /// défilement du menu déplié (glisse au lieu de sauter quand la liste défile : Sport → Paramètres)
    arscr: Anim,
    /// Shorts quittés par le menu : leur icône reste pleine jusqu'à l'ouverture de la rubrique survolée (sinon
    /// l'onglet d'avant, Accueil, se remplissait un instant)
    from_reel: bool,
    aov: Anim,
    tex: HashMap<String, u32>,
    want: HashSet<String>,
    /// miniatures en échec : (dernier essai, nombre d'échecs) ; redemandées après 1, 2, 4… 60 s
    thumb_retry: HashMap<String, (Instant, u32)>,
    res: HashMap<String, (net::Res, Instant)>,
    asked: HashSet<String>,
    focus_at: Instant,
    playing: Option<Playing>,
    paused: bool,
    /// écran gardé allumé (dernier état envoyé à Android)
    kept: bool,
    /// relances de la lecture en cours : (vidéo, nombre, première, dernière)
    recov: Option<(String, u32, Instant, Instant)>,
    /// décodeur vidéo indisponible : (vidéo, échecs, premier échec)
    decfails: Option<(String, u32, Instant)>,
    /// 4K impossible (mémoire vidéo de la TV) jusqu'à cet instant : 1080p au plus
    pub(super) hires_off: Option<Instant>,
    ov_until: Instant,
    ov_hide: bool,
    ov_focus: usize, // 0 barre, 1 précédente, 2 lecture/pause, 3 suivante
    seek: Option<(i64, Instant)>,
    /// horloge à l'écran : minute affichée (redessin à chaque changement)
    clock_min: u32,
    /// touche d'avance maintenue : (sens, début de l'appui, dernière répétition, dernier pas appliqué)
    hold: Option<(i64, Instant, Instant, Instant)>,
    /// chapitres de la vidéo en cours (début en ms, titre), tirés de sa description comme le fait YouTube
    chapters: Vec<(i64, String)>,
    /// dernière recherche lancée (cible ms, instant) : l'horloge du son met un instant à s'y recaler
    seek_last: Option<(i64, Instant)>,
    /// avance rapide aux flèches, comme l'appli YouTube : rien n'est appliqué avant OK (Retour annule)
    seek_wait: bool,
    /// curseur de l'avance rapide qui glisse vers la position choisie (ms) : départ, arrivée, début du glissement
    /// (courbe de sortie douce sur une durée fixe, relancée à chaque appui)
    aseek_from: f32,
    aseek_to: f32,
    aseek_t0: Instant,
    aseek_on: bool,
    /// barre de lecture sélectionnée : plus épaisse (8 → 12 px), en douceur
    abar: Anim,
    /// épaisseur du morceau de barre où se trouve le curseur (avance rapide : lui seul s'épaissit)
    acur: Anim,
    /// rangée des chapitres de l'avance rapide : chapitre sélectionné (après Haut), dernier redessin demandé
    chap_nav: Option<usize>,
    /// glissement de la rangée des chapitres (décalage de départ, d'arrivée, début, dernier dessin)
    strip_from: f32,
    strip_to: f32,
    strip_t0: Instant,
    strip_seen: Instant,
    /// avance rapide annulée : le curseur revient en glissant (position de départ, début)
    aret: Option<(f32, Instant)>,
    /// avance rapide commencée commandes masquées : seulement la barre (fine) et l'aperçu, comme YouTube ;
    /// commencée depuis la barre affichée : tout reste affiché
    scrub_min: bool,
    strip_at: Option<Instant>,
    /// miniatures des chapitres (adresses données par YouTube)
    chap_th: Vec<String>,
    /// courbe « les plus regardés » (intensités 0 à 1)
    heat: Vec<f32>,
    /// arrêt à un chapitre : position (et sens) qu'aurait donnée l'appui, reprise à l'appui suivant
    seek_grid: Option<(i64, i64)>,
    /// vidéo mise en pause le temps de choisir l'endroit (relancée à la validation ou à l'annulation)
    seek_pause: bool,
    /// avance rapide aux flèches : la position choisie est calée sur l'image clé voisine (reprise immédiate)
    seek_snap: bool,
    /// premier appui sur Retour (réglages « deux appuis »)
    back_at: Option<Instant>,
    /// section de départ à ouvrir dès que l'écran est prêt
    start_pending: bool,
    /// page Sections : (ligne, colonne 0 nom / 1 œil / 2 maison, section saisie)
    sec: (usize, usize, bool),
    /// miniatures à recharger (réglage DeArrow changé)
    flush_tex: bool,
    /// aperçu vidéo muet de la carte sélectionnée
    pv: Option<yt::Prev>,
    /// image par image en pause : (position visée en ms, début, en arrière)
    fstep: Option<(i64, Instant, bool, bool)>,
    /// image montrée par le dernier pas (point de départ du suivant), oubliée à la reprise
    fstep_at: Option<i64>,
    /// mode audio seul (écran pochette) ; choisi à la main pour cette vidéo ; vidéo concernée
    audio_only: bool,
    /// économiseur d'écran : dernière touche, affiché depuis, écran gardé allumé (dernier rappel)
    last_input: Instant,
    saver: Option<Instant>,
    saver_keep: Option<Instant>,
    av_manual: bool,
    av_for: Option<String>,
    /// carte sélectionnée au dernier dessin : (id, x, y, l, h de la miniature)
    foc_card: std::cell::RefCell<Option<(String, f32, f32, f32, f32)>>,
    /// décorations festives : planche chargée (fête, texture), et carte décorée depuis quand (fondu d'arrivée)
    deco_tex: std::cell::Cell<(u8, u32)>,
    deco_at: std::cell::RefCell<Option<(String, Instant)>>,
    /// cast : un téléphone pilote la TV ; position de départ demandée ; dernier état envoyé ; code affiché
    cast_active: bool,
    seek_hold: Option<Instant>,
    /// vidéo reçue d'un téléphone pendant que l'appli était fermée ou en arrière-plan : lancée une fois l'écran prêt
    cast_wait: Option<String>,
    cast_at: Option<(String, i64)>,
    cast_sig: (String, i32),
    cast_up: String,
    /// glissements : boutons du lecteur, sélection et défilement des réglages de la vidéo ; coches animées
    gbtn: Glide,
    gsheet: Glide,
    gsscr: Glide,
    /// page Recherche (rectangle, rayon) ; choix des Paramètres (sélection, défilement)
    gsrch: Glide,
    gsrad: Glide,
    gsetp: Glide,
    gsets: Glide,
    /// menu de l'appui long (sélection, défilement), colonne de droite du lecteur, écran de fin,
    /// « Qui regarde ? » (rectangle, rayon), fenêtres de confirmation
    gmenu: Glide,
    gmscr: Glide,
    gpan: Glide,
    gend: Glide,
    gpick: Glide,
    gpkr: Glide,
    gconf: Glide,
    /// arrondi de la sélection de la colonne de droite du lecteur (ronds J'aime… → cartes)
    gprad: Glide,
    /// en-tête d'une chaîne (micro, recherche, description, Lire le mix, S'abonner)
    gchan: Glide,
    /// boutons du haut des pages (accueil, historique, recherche) : sélection, arrondi
    gtop: Glide,
    /// sélection qui glisse : boutons des Shorts (et leur arrondi), liste des Abonnements, barre des Abonnements
    /// et des Paramètres (micro ↔ barre)
    gsbtn: Glide,
    gsbtnr: Glide,
    gsubl: Glide,
    gtopr: Glide,
    /// pages des Paramètres (sections, passages…) et menus déroulants : sélection, (arrondi, opacité)
    ged: Glide,
    gedr: Glide,
    gpop: Glide,
    gpopr: Glide,
    chk: std::cell::RefCell<HashMap<String, (bool, Instant)>>,
    chk_at: std::cell::Cell<Option<Instant>>,
    /// compte par défaut choisi (Paramètres) : Retour sur le menu ferme l'appli au lieu d'ouvrir « Qui regarde ? »
    def_on: bool,
    /// dernier état de lecture envoyé au serveur pour Home Assistant (vidéo, état)
    ha_sig: (String, i32),
    cast_sent: Instant,
    cast_code: Option<String>,
    /// historique YouTube : session web du compte (cookies), nom du compte web, adresse de la page de liaison,
    /// vidéo déclarée, instant du dernier envoi, état de pause envoyé
    web_cookie: Option<String>,
    /// session web refusée par YouTube (à relier) ; dernière vérification
    web_bad: bool,
    web_checked: Option<Instant>,
    /// menu de gauche : compte sélectionné (au-dessus de Rechercher, « Qui regarde ? » à droite)
    rail_acct: bool,
    /// menu : entrée survolée depuis cet instant (la section s'affiche à droite après un court arrêt)
    rail_hover: Option<Instant>,
    /// page sans rangées depuis cet instant (squelette de chargement au-delà d'un seuil)
    empty_since: Option<Instant>,
    /// « Qui regarde ? » : début de l'animation des comptes (pile de pièces qui se dépile)
    acct_anim: Option<Instant>,
    /// pages des rubriques déjà chargées (affichage immédiat au survol), 5 min
    pcache: HashMap<String, (Instant, yt::LPage)>,
    /// miniatures décodées en attente d'envoi au GPU (quelques-unes par trame : pas de trame lente)
    tex_q: std::collections::VecDeque<(String, i32, i32, Vec<u8>)>,
    /// pages affichées depuis un cache périmé, rechargées en arrière-plan (la sélection est gardée à l'arrivée)
    reval: HashSet<String>,
    /// rubriques du menu préchargées en arrière-plan (réponse rangée dans le cache, sans rien afficher)
    prefetch: HashSet<String>,
    prefetch_at: Option<Instant>,
    /// haut de l'accueil sélectionné : 1 micro, 2 barre de recherche (0 : les rangées)
    hbar: u8,
    /// recherche dans l'historique (ouverte depuis la barre de l'historique)
    hsearch: bool,
    /// recherche limitée à une rubrique (gaming, live, podcasts, music, news, sports) ou à une liste de la TV
    /// (wl : À regarder plus tard, pl : Playlists) ; vide : tout YouTube
    sscope: &'static str,
    /// recherche ouverte depuis la barre de l'accueil : bouton ← au lieu du menu ; page à retrouver
    search_back: Option<(usize, usize, Vec<usize>)>,
    /// minuteur de mise en veille : arrêt à cet instant, ou à la fin de la vidéo en cours
    sleep_at: Option<Instant>,
    sleep_end: bool,
    /// lecture en boucle de la vidéo en cours (⚙ du lecteur)
    looping: Option<String>,
    /// lecture automatique : vidéo suivante (id, titre) lancée à la fin du compte à rebours (OK : tout de suite,
    /// Retour : annuler)
    /// (vidéo, échéance du compte à rebours, compte à rebours arrêté)
    upnext: Option<(Item, Instant, bool)>,
    /// compte à rebours annulé pour cette vidéo (pas de nouvelle carte avant la fin)
    up_skip: Option<String>,
    /// icône « croix directionnelle » de « Liens dans la vidéo »
    dpad: Option<u32>,
    mlogo: Option<u32>,
    /// logos d'Ultimate Smart Tube (simple, combiné) : textures chargées une fois (0 : pas encore)
    logo_s: std::cell::Cell<u32>,
    /// logo de Google (QR code de l'étape 1 : connexion Google), chargé une fois
    logo_g: std::cell::Cell<u32>,
    /// étape d'ajout de compte / de liaison déjà envoyée au panneau d'administration
    pair_sig: String,
    logo_f: std::cell::Cell<u32>,
    /// écran de fin : éléments du créateur, élément sélectionné (ou carte « À suivre » / ✕), vidéo terminée
    es: Vec<yt::Es>,
    es_foc: usize,
    ended: bool,
    /// « Liens dans la vidéo » : navigation entre les éléments ouverte par Haut (la vidéo continue)
    es_nav: bool,
    /// éléments de l'écran de fin affichés au dernier dessin (redessin quand ils apparaissent / disparaissent)
    es_shown: bool,
    /// vidéo mise en pause en entrant dans « Liens dans la vidéo » (relancée en sortant)
    es_paused: bool,
    /// « Statistiques pour les geeks » affichées (⚙ du lecteur), dernier redessin
    geek: bool,
    geek_t: Instant,
    /// sous-menu ouvert depuis « Paramètres » : ligne à resélectionner au retour
    sheet_back: Option<usize>,
    /// qualité choisie pour la vidéo en cours (⚙ → Qualité) : (vidéo, hauteur max) ; sinon le réglage général
    q_force: Option<(String, i32)>,
    /// historique des graphes (vitesse de connexion Kbit/s, activité réseau Ko, tampon s), octets déjà comptés,
    /// identifiant de lecture affiché (sCPN)
    geek_hist: std::collections::VecDeque<(f32, f32, f32)>,
    geek_dl: u64,
    /// nombre de points mesurés (position d'écriture du graphe circulaire)
    geek_n: u64,
    geek_cpn: String,
    web_name: Option<String>,
    /// liaison en cours : (adresse de la page du serveur, code affiché), dernière demande d'état
    web_link: Option<(String, String)>,
    /// écran « Lier votre compte YouTube » (plein écran, comme la connexion de l'appli TV) et son QR code
    link_scr: bool,
    web_qr: Option<(usize, Vec<bool>)>,
    /// écran de liaison ouvert juste après l'ajout du compte (« Étape 2 sur 2 »)
    link_step: bool,
    login_qr: Option<(usize, Vec<bool>)>,
    web_poll: Instant,
    hist_id: Option<String>,
    hist_at: Instant,
    /// envois de temps regardé pour la vidéo en cours (cadence de l'appli web : 10, 20, 30 s puis toutes les 40 s)
    hist_n: u32,
    /// début du prochain morceau regardé quand il ne suit pas le précédent (saut dans la vidéo)
    hist_seg: Option<f64>,
    /// prochain envoi : la vidéo est quittée (envoi final, comme le lecteur web en quittant la page)
    hist_final: bool,
    hist_paused: bool,
    pending_play: Option<(String, Option<(usize, usize)>)>,
    drawn_once: bool,
    /// dernière vidéo préparée (décodeur + début des flux)
    prepared: Option<String>,
    // YouTube complet : fiche de la vidéo, avatars, panneaux, page de chaîne
    info: Option<yt::VInfo>,
    playing_id: Option<String>,
    avatars: HashMap<String, u32>,
    /// taille (octets) et arrivée de chaque image de `avatars` : budget mémoire (les plus anciennes libérées)
    av_meta: HashMap<String, (usize, Instant)>,
    av_bytes: usize,
    avatar_asked: HashSet<String>,
    panel: u8, // 0 aucun, 1 description, 2 commentaires
    pscroll: usize,
    desc_wrap: Vec<String>,
    /// carte sélectionnée dans le panneau (fiche, commentaires, chaîne) et pile de retour
    pfocus: usize,
    pstack: Vec<(u8, usize)>,
    /// défilement de la colonne de droite (commentaires)
    apan: Anim,
    /// vidéo réduite : (de, vers, départ) — 0 plein écran, 1 cadre de la fiche
    vb: (f32, f32, Instant),
    /// position du plan vidéo à appliquer une fois la vidéo cachée
    vbr: Option<(i32, i32, i32, i32)>,
    /// lignes des commentaires, découpées à la largeur des cartes
    cwrap: Vec<Vec<String>>,
    /// vidéos suggérées sous le lecteur (grille de 3 colonnes), vidéo suivante, focus dans la grille
    sugg: Vec<Item>,
    sugg_for: Option<String>,
    sugg_auto: Option<String>,
    sg: Option<(usize, usize)>,
    /// 0 boutons du lecteur, 1 grille ; rangée de la grille (animées)
    asg: Anim,
    agr: Anim,
    /// vidéos lues avant celle-ci (bouton Précédente)
    phist: Vec<String>,
    /// page de chaîne : bouton sélectionné dans l'en-tête (0 mix, 1 abonnement), en-tête affiché (animé)
    hb: usize,
    ahdr: Anim,
    /// page Abonnements : liste, contenu affiché, entrée sélectionnée / affichée, focus dans la liste,
    /// contenus déjà chargés, sélection en attente (chargée après 300 ms sans bouger), défilement de la liste
    spage: Option<yt::SubsPage>,
    srows: Vec<Row>,
    sli: usize,
    ssel: usize,
    sin: bool,
    /// Abonnements : filtre des chaînes de la colonne (saisi dans la recherche), liste complète gardée pendant le
    /// filtre, barre « Rechercher une chaîne » sélectionnée
    sub_q: String,
    sub_full: Option<Vec<yt::SubEntry>>,
    sub_bar: bool,
    /// Paramètres : barre « Rechercher dans les paramètres » sélectionnée
    set_bar: bool,
    /// Abonnements : flèche retour du sous-écran de recherche, bouton « Accéder à la chaîne » sélectionnés ;
    /// liste des chaînes repoussée à gauche (0 affichée, 1 masquée) ; en-tête de chaque chaîne (UC…, @)
    sub_back: bool,
    sub_hdr: bool,
    /// micro sélectionné (à gauche de la barre) : Abonnements, Paramètres
    sub_mic: bool,
    set_mic: bool,
    asl: Anim,
    shead: HashMap<String, (String, String)>,
    stabs: HashMap<String, Vec<Row>>,
    spend: bool,
    alist: Anim,
    /// recherche : saisie, suggestions, historique (sur la TV), résultats, zone (0 liste, 1 clavier, 2 rangées),
    /// touche du clavier, disposition (0 lettres, 1 chiffres, 2 accents), suggestions à demander
    sq: String,
    ssug: Vec<String>,
    shist: Vec<String>,
    sres: Vec<Row>,
    sfoc: u8,
    /// recherche : zone quittée pour le bouton ← (2 = résultats, qui restent affichés)
    sfrom: u8,
    skey: usize,
    skm: u8,
    sli2: usize,
    sask: bool,
    /// recherche automatique à lancer (dès 4 caractères, après une courte pause de saisie)
    sauto: bool,
    /// recherche dans l'historique : jeton des résultats suivants, demande en cours
    smore: String,
    sbusy: bool,
    /// requête de la recherche automatique en cours (ses résultats ne prennent pas la sélection)
    squiet: String,
    /// recherches faites dans l'historique (les plus récentes d'abord)
    hshist: Vec<String>,
    /// Bibliothèque : pile des pages ouvertes (Bibliothèque > Historique, playlist…)
    lstack: Vec<yt::LPage>,
    /// lecteur de Shorts : actif, liste, position, suite, sélection (0 vidéo, 1 j'aime, 2 commentaires, 3 plus,
    /// 4 S'abonner, 5 chaîne, 6 titre), couleur dominante de chaque Short (tirée de sa miniature)
    reel: bool,
    rlist: Vec<String>,
    /// animations des menus : page affichée (rubrique, page de la Bibliothèque, catégorie des réglages) et
    /// réglage sélectionné, avec l'heure de leur dernier changement (fondu et léger glissement)
    page_seen: String,
    page_at: Instant,
    seti_seen: usize,
    /// sous-page de la Bibliothèque : flèche retour à gauche sélectionnée
    lback: bool,
    /// historique : filtre (0 Tout, 1 Musique, 2 Shorts, 3 Podcasts, 4 Vidéos), suspendu, menu du filtre ouvert
    hpaused: bool,
    hist_act: Option<Instant>,
    subs_none: bool,
    /// accueil sans vidéos (compte neuf) : message de YouTube au lieu du squelette
    home_nudge: Option<(String, String)>,
    hfdrop: Option<usize>,
    /// page de playlist : bouton sélectionné à gauche (0 : la liste a la main, 1 : boucle, 2 : description)
    plbtn: u8,
    /// lecture en boucle de la playlist (bouton de sa page) : après la dernière vidéo, la première
    pl_loop: bool,
    /// réglage (ou catégorie) affiché avant, et sens du déplacement (1 vers le bas, -1 vers le haut, 0 autre)
    seti_prev: Option<usize>,
    seti_dir: f32,
    /// Paramètres : position (y) du fond de la sélection, qui glisse ; niveau/catégorie où il a été posé
    aseth: Anim,
    aseth_k: usize,
    seti_at: Instant,
    /// accueil : jeton de suite de chaque rangée (titre → jeton), demandes en cours
    hmore: HashMap<String, String>,
    hmore_busy: HashSet<String>,
    /// étiquettes des Shorts venus d'une rangée (« Nouveauté »…), affichées au-dessus du titre dans le lecteur
    rbadges: HashMap<String, String>,
    ridx: usize,
    rcont: Option<String>,
    rfoc: usize,
    /// arrivée sur la vidéo (contour blanc 3 s, puis gris)
    rfoc_at: Instant,
    /// Short où l'on s'est abonné : la ligne « Abonné » reste affichée
    rsub: Option<String>,
    /// chaîne ouverte depuis un Short : Retour revient sur le Short
    chan_reel: bool,
    /// cloche du bouton « Abonné » (Shorts) : (vidéo, état, choix (état, jeton)) ; vidéo déjà demandée
    rnotif: Option<(String, String, Vec<(String, String)>)>,
    rnotif_asked: String,
    /// menu déroulant du bouton « Abonné » ouvert : entrée sélectionnée (0 toutes, 1 personnalisées, 2 aucune,
    /// 3 se désabonner)
    rdrop: Option<usize>,
    /// Short qui recommence (saut à 0) : l'image reste affichée, pas de cadre noir
    rloop: bool,
    /// Short suivant par le défilement automatique : panneau / menu ouvert gardé
    reel_keep: bool,
    /// début du chargement du Short affiché, et état « prêt » au dernier dessin (redessin au changement)
    rload_at: Instant,
    rready_seen: bool,
    /// page de chaîne : panneau « À propos » ouvert ; onglet ouvert depuis la chaîne (Retour y revient : r, cols)
    chan_about: bool,
    chan_tab_ret: Option<(usize, Vec<usize>)>,
    /// bouton de tri sélectionné (page d'onglet de chaîne), None : la grille a la main
    lchip: Option<usize>,
    /// SponsorBlock : fenêtre « OK pour passer » (segment, début, fin, catégorie), son coupé, page de réglages
    /// (rangée, colonne, menu ouvert : 0 aucun / 1 actions / 2 couleurs, choix dans le menu)
    sb_prompt: Option<(usize, i64, i64, String)>,
    sb_muted: bool,
    /// cartes masquées par « Pas intéressé » / « Ne pas recommander la chaîne » : vidéo → (entrée du menu, libellé) ;
    /// la carte devient un encart avec « Annuler » (comme l'appli TV)
    hidden: HashMap<String, (usize, String)>,
    sbp: (usize, usize, u8, usize),
    /// Paramètres › Affichage : couleurs (barre, cadre), boutons du lecteur, sélecteur de couleur
    look: look::Look,
    /// page « Vidéo entière » : ligne (0 étiquette, puis les rubriques), colonne (catégorie)
    sbvp: (usize, usize),
    /// Paramètres › Système › Administration du serveur
    adm: yt::Adm,
    /// réglages en cours d'application depuis le serveur (pas renvoyés)
    syncing: bool,
    /// Paramètres › Contenus › Liste noire : ligne choisie, saisie d'un mot-clé au clavier TV (texte en cours)
    blk: (usize, Option<String>),
    /// dictée en cours pour : 0 la recherche, 1 un commentaire
    vfor: u8,
    /// avis donnés aux commentaires depuis cette TV : commentaire → 1 J'aime, -1 Je n'aime pas
    cm_vote: HashMap<String, i8>,
    /// commentaire ouvert (panneau « Réponses ») : indice, texte découpé, réponses et leur découpage
    copen: usize,
    cowrap: Vec<String>,
    creplies_for: String,
    creplies: Vec<yt::Cmt>,
    crwrap: Vec<Vec<String>>,
    /// « Enregistrer la vidéo » : vidéo, playlists (id, nom, contient), vignettes
    spls_for: String,
    spls: Vec<(String, String, bool)>,
    spls_th: Vec<String>,
    /// piste audio choisie pour la vidéo en cours (Plus → Piste audio) : (vidéo, piste)
    a_force: Option<(String, String)>,
    /// Signaler : motifs de YouTube, motif principal choisi
    reasons: Vec<(String, String, Vec<(String, String)>)>,
    /// signalement d'un commentaire en cours (vidéo, commentaire) : les motifs affichés sont ceux du site
    creport: Option<(String, String)>,
    reason_i: usize,
    tcol: HashMap<String, Rgba>,
    /// dernier arrêt de lecture (pas de décodeur préparé juste après : la mémoire 4K n'est pas encore libre)
    stopped_at: Instant,
    /// positions de reprise (ms) de cette TV, dernière sauvegarde pendant la lecture
    pos: HashMap<String, i64>,
    pos_loaded: bool,
    pos_at: Instant,
    pos_written: Instant,
    /// paramètres (fichier settings.txt « clé=valeur ») ; page : entrée sélectionnée, choix, focus à droite
    prefs: HashMap<String, String>,
    set_i: usize,
    /// Paramètres : catégorie choisie (indice dans SETTINGS) et entrée dans la catégorie (sinon : liste des catégories)
    set_c: usize,
    set_lv: bool,
    set_o: usize,
    set_in: bool,
    set_confirm: bool,
    aset: Anim,
    /// sous-titres : pistes de la vidéo en cours, piste affichée, textes, repère du dernier affichage
    cc_tracks: Vec<(usize, String, String, bool)>,
    cc_for: Option<String>,
    cc_sel: Option<usize>,
    cues: Vec<(i64, i64, String)>,
    cue_last: (usize, usize),
    /// panneau du lecteur : 0 aucun, 1 sous-titres, 2 vitesse ; entrée sélectionnée ; vitesse
    sheet: u8,
    sheet_i: usize,
    speed: f32,
    /// vitesse retenue par chaîne (nom de la chaîne -> vitesse), speeds.txt ; chaîne de la vidéo en cours
    ch_speed: Option<HashMap<String, f32>>,
    cur_ch: String,
    /// menu d'options ouvert (appui long, bouton Enregistrer), planches de miniatures de la vidéo en cours
    menu: Option<yt::MenuSt>,
    sb: Option<(String, yt::Sb)>,
    /// lecture d'une playlist dans l'ordre
    queue: Vec<String>,
    qpos: usize,
    /// mise à jour en attente (installée hors lecture)
    update: Option<(String, String)>,
    /// page Mise à jour : notes, sélection (0 bouton, 1 bloc), défilement du bloc (actif, première ligne),
    /// recherche en cours
    changelog: Option<String>,
    upd_sel: u8,
    upd_scroll: bool,
    upd_line: usize,
    upd_busy: bool,
    /// écran « Qui regarde ? » : comptes (profil, chaîne, nom), sélection, ouvert au démarrage
    picker: Option<(Vec<(String, String, String)>, usize, bool)>,
    /// « Qui regarde ? » : ligne sélectionnée (0 comptes, 1 roue du compte, 2 « Regarder en tant qu'invité »)
    pk_row: u8,
    /// clavier TV (clavier du système) ouvert
    ime_open: bool,
    /// position du curseur (unités UTF-16) dans la saisie en cours ; None : en fin de texte
    ime_sel: Option<usize>,
    /// @identifiant, e-mail et verrou de chaque profil (lus dans leurs fichiers)
    pinfo: HashMap<String, (String, String, bool)>,
    /// paramètres d'un compte (roue) : profil, entrée sélectionnée, suppression armée
    acct_panel: Option<(String, usize, Option<Instant>)>,
    /// écran du code de verrouillage
    pin: Option<yt::Pin>,
    /// adresse du serveur en cours de modification (écran d'accueil, ou Paramètres › Système › Serveur)
    sed: Option<yt::SrvEd>,
    /// compte courant déverrouillé par son code (ou sans verrou)
    unlocked: bool,
    /// recherche vocale : écoute en cours, texte entendu, niveau sonore (lissé)
    vlisten: bool,
    /// SponsorBlock : segments de la vidéo en cours, déjà sautés (on peut y revenir à la main)
    skips: Vec<(i64, i64, String)>,
    skips_for: Option<String>,
    /// SponsorBlock : vidéo en cours entièrement sponsorisée / en accès exclusif (catégorie)
    sb_full: Option<String>,
    /// SponsorBlock : vidéos entièrement sponsorisées / autopromotion / accès exclusif (catégorie ; None : vérifiée,
    /// rien), et vidéos déjà demandées au serveur ; pastille du lecteur affichée jusqu'à
    sbf: HashMap<String, Option<String>>,
    sbf_asked: HashSet<String>,
    sbf_until: Instant,
    /// chat du direct en cours : vidéo suivie, derniers messages (auteur, texte, montant d'un Super Chat)
    chat_for: Option<String>,
    chat: std::collections::VecDeque<yt::ChatMsg>,
    /// chat du direct affiché (bouton « Chat en direct » du lecteur ; au départ : réglage « Chat des directs »)
    chat_show: bool,
    /// vidéo demandée par Android TV, lancée dès que l'écran est prêt (après « Qui regarde ? »)
    open_req: Option<String>,
    skipped: HashSet<usize>,
    vtext: String,
    vlvl: Anim,
    /// vidéo à lancer une fois la surface vidéo recréée, et numéro de l'ancienne surface
    replay: Option<(String, Option<(usize, usize)>)>,
    wait_gen: Option<u64>,
    comments: Vec<yt::Cmt>,
    cnext: Option<String>,
    cload: bool,
    comments_for: Option<String>,
    chan: Option<yt::Chan>,
    chan_rows: Vec<Row>,
    prev: Option<(usize, usize, Vec<usize>)>,
    /// chaînes ouvertes depuis une chaîne : (chaîne, rangées, rangée, colonnes) de la précédente, pour Retour
    chan_stack: Vec<(yt::Chan, Vec<Row>, usize, Vec<usize>)>,
    hdr: bool,
    chan_for_video: Option<String>,
    /// chaîne ouverte depuis le lecteur : vidéo à reprendre (même position) en quittant la chaîne
    chan_ret: Option<String>,
    /// compte connecté : (id de chaîne, nom) — avatar et nom en haut du menu
    me: Option<(String, String)>,
    /// confirmation de désabonnement en attente : (chaîne, nom)
    confirm: Option<(String, String)>,
    /// texte de la confirmation qui vient d'être validée (commentaire dicté)
    confirm_text: Option<String>,
}

impl St {
    fn rows(&self) -> &[Row] {
        if self.tab == 2 {
            &self.chan_rows
        } else if self.tab == 1 && self.spage.is_some() {
            &self.srows
        } else if self.tab == 4 {
            self.lstack.last().map_or(&[][..], |p| &p.rows[..])
        } else if self.tab == 3 {
            if !self.sres.is_empty() {
                &self.sres
            } else if !self.home.is_empty() && !self.hsearch && self.sscope.is_empty() && self.sq.is_empty() {
                &self.home[..1]
            } else {
                &[]
            }
        } else if self.tab == 0 && !self.home.is_empty() {
            &self.home
        } else {
            &self.subs
        }
    }
    fn cur(&self) -> Option<&Item> {
        let rows = self.rows();
        rows.get(self.r).and_then(|r| r.items.get(*self.cols.get(self.r).unwrap_or(&0)))
    }
    fn reset_focus(&mut self) {
        self.r = 0;
        self.cols = vec![0; self.rows().len()];
        self.ax = vec![Anim::default(); self.cols.len()];
        self.ay.snap(0.0);
        self.focus_at = Instant::now();
    }
    fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    fn sync_back(&self) {
        let exits = match &self.picker {
            // code de verrouillage, paramètres du compte, roue ou « invité » sélectionnés : Retour y revient
            _ if self.pin.is_some() || self.acct_panel.is_some() => false,
            // économiseur affiché : Retour le ferme seulement (retour là où on était)
            _ if self.saver.is_some() => false,
            Some(_) if self.pk_row != 0 => false,
            Some(p) => p.2 && (self.pref("exit2") != "1" || self.back_armed()),
            None => self.at_root() && (self.pref("exit2") != "1" || self.back_armed()),
        };
        BACK_EXITS.store(exits, Relaxed);
        SCREEN.store(if self.playing.is_some() { 2 } else if self.rows().is_empty() { 0 } else { 1 }, Relaxed);
    }
    /// Un glissement (fond de sélection) est en cours : trames enchaînées.
    fn glides_busy(&self) -> bool {
        [&self.gbtn, &self.gsheet, &self.gsscr, &self.gsrch, &self.gsrad, &self.gsetp, &self.gsets, &self.gmenu, &self.gmscr, &self.gpan, &self.gend, &self.gpick, &self.gpkr, &self.gconf, &self.gprad, &self.gchan, &self.gtop, &self.gtopr, &self.ged, &self.gedr, &self.gpop, &self.gpopr, &self.gsbtn, &self.gsbtnr, &self.gsubl].iter().any(|g| g.busy()) || self.deco_busy()
    }
    /// Diagnostic : ce qui entretient l'animation (glissements en cours, coches, fondus du lecteur).
    fn anim_why(&self) -> String {
        let n = ["btn", "sheet", "sscr", "srch", "srad", "setp", "sets", "menu", "mscr", "pan", "end", "pick", "pkr", "conf", "prad", "chan", "top", "topr", "ed", "edr", "pop", "popr"];
        let g = [&self.gbtn, &self.gsheet, &self.gsscr, &self.gsrch, &self.gsrad, &self.gsetp, &self.gsets, &self.gmenu, &self.gmscr, &self.gpan, &self.gend, &self.gpick, &self.gpkr, &self.gconf, &self.gprad, &self.gchan, &self.gtop, &self.gtopr, &self.ged, &self.gedr, &self.gpop, &self.gpopr];
        let mut w: Vec<String> = n.iter().zip(g).filter(|(_, g)| g.busy()).map(|(n, g)| format!("g{n}{:?}", g.r.get().map(|v| v.round() as i32))).collect();
        if self.chk_at.get().is_some_and(|t| t.elapsed() < Duration::from_millis(yt::CHK_MS + 40)) {
            w.push("coche".into());
        }
        for (n, a) in [("bar", &self.abar), ("cur", &self.acur), ("ov", &self.aov), ("vlvl", &self.vlvl), ("pan", &self.apan), ("list", &self.alist)] {
            if a.v != a.to {
                w.push(format!("a{n}"));
            }
        }
        if self.vb.0 != self.vb.1 {
            w.push("vb".into());
        }
        if self.toast.is_some() {
            w.push("bulle".into());
        }
        if self.sb_prompt.is_some() {
            w.push("sb".into());
        }
        w.join(",")
    }
    fn ov_visible(&self) -> bool {
        self.sheet != 0 || self.seek.is_some() || self.ov_until > Instant::now() || (self.paused && !self.ov_hide)
    }
    fn show_ov(&mut self) {
        self.ov_until = Instant::now() + Duration::from_secs(5);
        self.ov_hide = false;
    }
    /// Cibles des animations d'après l'état courant.
    fn targets(&mut self) {
        if self.ax.len() != self.cols.len() {
            self.ax = self.cols.iter().map(|&c| Anim { v: c as f32, to: c as f32 }).collect();
        }
        self.ay.set(self.r as f32);
        for (a, &c) in self.ax.iter_mut().zip(&self.cols) {
            a.set(c as f32);
        }
        self.arail.set(if self.rail { 1.0 } else { 0.0 });
        self.asg.set(if self.sg.is_some() { 1.0 } else { 0.0 });
        self.ahdr.set(if self.hdr { 1.0 } else { 0.0 });
        self.agr.set(self.sg.map_or(0.0, |(r, _)| r as f32));
        self.aov.set(if self.playing.is_some() && self.ov_visible() && self.panel == 0 { 1.0 } else { 0.0 });
        // avance rapide : le curseur part de la position actuelle et glisse vers chaque nouvelle cible
        match self.seek {
            Some((t, _)) if t != i64::MAX => {
                let tf = t as f32;
                if !self.aseek_on {
                    let p = self.shown_pos().unwrap_or(0) as f32;
                    (self.aseek_from, self.aseek_to, self.aseek_on) = (p, p, true);
                    self.aseek_t0 = Instant::now() - Duration::from_secs(1);
                }
                if tf != self.aseek_to {
                    self.aseek_from = self.aseek_v();
                    self.aseek_to = tf;
                    self.aseek_t0 = Instant::now();
                }
            }
            _ => self.aseek_on = false,
        }
        // épaisseurs de la barre, comme YouTube : 8 px sur les boutons ; 12 px quand elle est sélectionnée ;
        // pendant l'avance rapide, seul le chapitre du curseur reste à 12 px ; parcours des chapitres : tout à 8 px
        let fb = self.playing.is_some() && self.ov_focus == 0;
        let scrubbing = self.seek_wait && self.seek.is_some();
        self.abar.set(if fb && !scrubbing { 1.0 } else { 0.0 });
        self.acur.set(if fb && self.chap_nav.is_none() { 1.0 } else { 0.0 });
        // menu Paramètres du lecteur : la vidéo se réduit à gauche comme dans l'appli YouTube, et revient en
        // plein écran à la fermeture
        if self.playing.is_some() && self.panel == 0 && !self.reel {
            if self.sheet != 0 && self.vb.1 < 0.5 {
                self.vid_to(1.0);
            } else if self.sheet == 0 && self.vb.1 > 0.5 {
                self.sheet_back = None;
                self.vid_to(0.0);
            }
        }
    }
    fn step(&mut self, dt: f32) -> bool {
        // changement de page ou de réglage : animation d'entrée (260 ms)
        // onglet de chaîne « UC…~tri~libellé » : le tri ne compte pas (même page, seules les vidéos changent)
        let lb = self.lstack.last().map_or(String::new(), |p| match p.b.splitn(3, '~').collect::<Vec<_>>()[..] {
            [id, _, l] if id.starts_with("UC") => format!("{id}~{l}"),
            _ => p.b.clone(),
        });
        let page = format!("{}/{}/{}/{}", self.tab, lb, self.set_lv, self.chan.as_ref().map_or("", |c| c.id.as_str()));
        if page != self.page_seen {
            // première image (démarrage) : pas d'animation
            if !self.page_seen.is_empty() {
                self.page_at = Instant::now();
            }
            self.page_seen = page;
        }
        // réglage sélectionné, ou catégorie survolée (liste des catégories) : la colonne de droite change
        let si = if self.set_lv { self.set_i } else { 10_000 + self.set_c };
        if si != self.seti_seen {
            // même niveau : la colonne de droite défile dans le sens du déplacement
            let same = (si >= 10_000) == (self.seti_seen >= 10_000);
            self.seti_prev = same.then_some(self.seti_seen);
            self.seti_dir = if !same { 0.0 } else if si > self.seti_seen { 1.0 } else { -1.0 };
            self.seti_seen = si;
            self.seti_at = Instant::now();
        }
        // Abonnements : liste repoussée à gauche dans le contenu (cible posée avant le pas d'animation, sinon
        // l'animation pouvait s'arrêter juste avant la fin : horloge masquée sans bouton)
        self.asl.set(if self.sin || self.rail || self.sub_bar || self.sub_back { 0.0 } else { 1.0 });
        // IP publique changée (box redémarrée) : les adresses gardées ne valent plus rien (403 au clic)
        if net::IP_CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed) {
            crate::l!("IP publique changée : résolutions gardées oubliées");
            let keep = self.playing_id.clone();
            self.res.retain(|k, _| Some(k) == keep.as_ref());
            for r in self.res.values_mut() {
                r.0.exp = 1;
            }
        }
        // lecture en cours (pas en pause) : l'écran reste allumé, l'économiseur d'Android ne se lance pas
        let keep = self.playing.is_some() && !self.paused;
        if keep != self.kept {
            self.kept = keep;
            crate::jv::keep(keep);
        }
        let mut any = self.page_at.elapsed() < Duration::from_millis(280)
            || self.seti_at.elapsed() < Duration::from_millis(300);
        any |= (self.aseek_on && self.aseek_t0.elapsed() < Duration::from_millis(230))
            | (self.strip_seen.elapsed() < Duration::from_millis(100) && self.strip_t0.elapsed() < Duration::from_millis(300))
            | self.aret.is_some_and(|r| r.1.elapsed() < Duration::from_millis(200)) | self.abar.step(dt, 0.01) | self.acur.step(dt, 0.01) | self.ay.step(dt, 0.002) | self.arail.step(dt, 0.004) | (self.reel && !self.reel_ready()) | self.arsel.step(dt, 0.3) | self.arscr.step(dt, 0.3) | self.aseth.step(dt, 0.3) | self.aov.step(dt, 0.02) | self.apan.step(dt, 0.5) | self.asg.step(dt, 0.004) | self.agr.step(dt, 0.002) | self.ahdr.step(dt, 0.003) | self.alist.step(dt, 0.5) | self.asl.step(dt, 0.004) | self.aset.step(dt, 0.5) | self.vlvl.step(dt, 0.01);
        self.vb_tick();
        any |= self.vb.0 != self.vb.1 && self.vb.2.elapsed() < Duration::from_millis(yt::VB_MS as u64 + 50);
        for a in self.ax.iter_mut() {
            any |= a.step(dt, 0.002);
        }
        any |= self.acct_anim.is_some_and(|t| t.elapsed() < Duration::from_millis(900));
        any |= self.glides_busy() | self.chk_at.get().is_some_and(|t| t.elapsed() < Duration::from_millis(yt::CHK_MS + 40));
        // Shorts : contour qui passe au gris après 3 s ; menu ouvert : pause dès la première image
        if self.reel && self.playing.is_some() {
            let t = self.rfoc_at.elapsed();
            any |= self.rfoc == 0 && t > Duration::from_millis(2900) && t < Duration::from_millis(4300);
            any |= self.rail && !self.paused;
        }
        // message (bulle) : apparition et disparition en fondu, même sur une vidéo sans commandes affichées
        any |= self.toast.as_ref().is_some_and(|t| t.1.elapsed() < Duration::from_millis(3050));
        // Short prêt (première image) : un dessin de plus pour retirer le cadre de chargement
        if self.reel {
            let r = self.reel_ready();
            if r != self.rready_seen {
                self.rready_seen = r;
                any = true;
            }
        }
        // SponsorBlock : la barre de la fenêtre « OK pour passer » se vide
        any |= self.sb_prompt.is_some();
        // Short qui se charge : la roue tourne
        any |= self.reel && (self.playing.is_some() || self.pending_play.is_some() || self.replay.is_some()) && !self.reel_ready();
        any
    }

    /// Carte d'une vidéo, où qu'elle soit affichée (pour son titre, sa chaîne, sa position de reprise).
    fn find_item(&self, id: &str) -> Option<Item> {
        let rows = [&self.home, &self.subs, &self.srows, &self.sres, &self.chan_rows];
        rows.iter()
            .flat_map(|r| r.iter())
            .chain(self.lstack.iter().flat_map(|p| p.rows.iter()))
            .flat_map(|r| r.items.iter())
            .chain(self.sugg.iter())
            .filter(|x| x.id == id)
            // la même vidéo peut figurer sur plusieurs pages : on garde la position de reprise la plus avancée
            .fold(None, |acc: Option<Item>, x| match acc {
                None => Some(x.clone()),
                Some(mut a) => {
                    a.start = a.start.max(x.start);
                    Some(a)
                }
            })
    }

    fn pos_file(&self) -> String {
        format!("{}/pos.txt", self.c.files)
    }

    /// Positions de reprise de cette TV (« id ms »), lues une fois.
    fn load_pos(&mut self) {
        if self.pos_loaded {
            return;
        }
        self.pos_loaded = true;
        if let Ok(s) = std::fs::read_to_string(self.pos_file()) {
            for l in s.lines() {
                if let Some((id, t)) = l.split_once(' ') {
                    if let Ok(t) = t.parse() {
                        self.pos.insert(id.to_owned(), t);
                    }
                }
            }
        }
    }

    fn save_pos(&self) {
        let s: String = self.pos.iter().map(|(id, t)| format!("{id} {t}\n")).collect();
        let _ = std::fs::write(self.pos_file(), s);
    }

    /// Note la position de la vidéo en cours (reprise + barre rouge) ; vidéo finie : oubliée.
    fn note_pos(&mut self, done: bool) {
        let Some(id) = self.playing_id.clone() else { return };
        let Some(p) = self.playing.as_ref().filter(|p| !p.live && p.dur > 0) else { return };
        if self.reel {
            return;
        }
        let dur = p.dur;
        let t = if done { dur } else { self.seek.map(|s| s.0).or_else(crate::play_pos_ms).unwrap_or(0) };
        self.load_pos();
        if t < 10_000 || t > dur - 20_000 {
            self.pos.remove(&id);
        } else {
            self.pos.insert(id.clone(), t);
        }
        if self.pos.len() > 500 {
            let k: Vec<String> = self.pos.keys().take(100).cloned().collect();
            for x in k {
                self.pos.remove(&x);
            }
        }
        let pct = ((t * 100) / dur.max(1)).clamp(1, 100) as u8;
        let set = |rows: &mut Vec<Row>| {
            for it in rows.iter_mut().flat_map(|r| r.items.iter_mut()).filter(|x| x.id == id) {
                it.pct = pct;
                it.start = if t > dur - 20_000 { 0 } else { (t / 1000) as u32 };
            }
        };
        set(&mut self.home);
        set(&mut self.subs);
        set(&mut self.srows);
        set(&mut self.sres);
        set(&mut self.chan_rows);
        for p in self.lstack.iter_mut() {
            set(&mut p.rows);
        }
        for it in self.sugg.iter_mut().filter(|x| x.id == id) {
            it.pct = pct;
        }
    }

    fn start_play(&mut self, id: &str, dur: i64, v: String, a: String, at: Option<(usize, usize)>) {
        // aperçu en cours : la vraie lecture le remplace (play_urls arrête ses fils), vidéo en plein écran
        // la vraie lecture est toujours en plein écran (un aperçu, même déjà annulé ailleurs — cast —, a pu
        // laisser le plan vidéo à la place d'une carte)
        self.pv = None;
        if !self.reel {
            // format d'origine (vidéo verticale, 4:3…) : bandes noires plutôt qu'une image étirée
            let (x, y, w, h) = self.full_rect_for(id);
            crate::jv::vr(x as i32, y as i32, w as i32, h as i32, 0);
        }
        let it = self.find_item(id).unwrap_or_default();
        crate::set_vcolor(self.res.get(id).map_or(0, |r| r.0.color));
        // volume : normalisation de YouTube (vidéos trop fortes baissées ; « volume stable » : trop faibles remontées)
        let loud = self.res.get(id).map_or(0.0, |r| r.0.loud);
        let db = match self.pref("drc") {
            "0" => 0.0,
            "1" => (-loud).min(4.0),
            _ => (-loud).min(0.0),
        };
        crate::set_gain(10f32.powf(db / 20.0));
        if db != 0.0 {
            crate::l!("volume : {db:+.1} dB (vidéo à {loud:+.1} dB de la cible)");
        }
        crate::play_urls(v, a);
        // reprise : la position la plus avancée entre celle de YouTube et celle de cette TV
        let cast_t = self.cast_at.take().filter(|x| x.0 == id).map(|x| x.1);
        if let Some(t) = cast_t.filter(|t| *t > 1000) {
            // cast : départ à la position du téléphone
            crate::play_start_at(t);
        } else if cast_t.is_none() && !self.reel && !it.live && dur > 0 && self.pref("resume") == "1" {
            self.load_pos();
            let t = self.pos.get(id).copied().unwrap_or(0).max(it.start as i64 * 1000);
            if t >= 10_000 && t < dur - 20_000 {
                crate::play_start_at(t);
            }
        }
        self.pos_at = Instant::now();
        let meta = [it.ch, it.meta].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" • ");
        let (seg, dvr) = self.res.get(id).map_or((5000, 0), |r| (r.0.seg, r.0.dvr));
        self.playing = Some(Playing { title: it.title, meta, dur, live: it.live || dur == 0, seg, dvr, at });
        self.playing_id = Some(id.to_owned());
        self.paused = false;
        self.seek = None;
        self.seek_last = None;
        self.seek_wait = false;
        self.seek_pause = false;
        if !(self.reel && self.reel_keep) {
            self.panel = 0;
        }
        self.ov_focus = yt::PLAY;
        self.info_for(id);
        // fiche déjà là (pas de nouvel événement) : chapitres pris tout de suite
        if let Some(v) = self.info.as_ref().filter(|i| i.id == id) {
            self.chapters = yt::chapters_of(v);
            self.chap_th = if v.chaps.len() >= 2 { v.chap_th.clone() } else { vec![] };
            self.heat = v.heat.clone();
            // vidéo absente des rangées (cast, lien) : titre pris dans la fiche
            let t = v.title.clone();
            if let Some(p) = self.playing.as_mut().filter(|p| p.title.is_empty()) {
                p.title = t;
            }
        }
        self.full_video();
        // défilement automatique des Shorts : on reste dans les commentaires / le menu Plus, mis à jour
        if self.reel && std::mem::take(&mut self.reel_keep) {
            self.reel_refresh(id);
        } else {
            self.sheet = 0;
            self.menu = None;
        }
        // direct : chat à droite (réglage « Chat des directs »)
        if self.chat_for.as_deref() != Some(id) {
            self.chat.clear();
            self.chat_for = None;
            yt::chat_stop();
            self.chat_show = it.live && !self.reel && self.pref("chat") != "0";
            if self.chat_show {
                self.chat_for = Some(id.to_owned());
                yt::chat_start(&self.c, id);
            }
        }
        if self.skips_for.as_deref() != Some(id) {
            self.skips.clear();
            self.sb_full = None;
            self.sbf_until = Instant::now() + Duration::from_secs(10);
            if !self.sbf.contains_key(id) && self.sbf_asked.insert(id.to_owned()) {
                yt::fetch_sbfull(&self.c, vec![id.to_owned()]);
            }
            self.skipped.clear();
            self.skips_for = Some(id.to_owned());
            if !it.live && !self.reel && self.sb_any() {
                yt::fetch_skip(&self.c, id);
            }
        }
        if self.sb.as_ref().is_none_or(|s| s.0 != id) {
            self.sb = None;
            // direct compris : planches du direct (une image par segment)
            if !self.reel {
                yt::fetch_sb(&self.c, id);
            }
        }
        if self.cc_for.as_deref() != Some(id) {
            self.cc_for = Some(id.to_owned());
            self.cc_tracks.clear();
            self.cc_sel = None;
            self.cues.clear();
            if !self.reel {
                yt::fetch_cc_list(&self.c, id);
            }
        }
        // vitesse : celle retenue pour cette chaîne (podcast en 1,5×…), sinon normale
        // (chaîne repérée par son identifiant, connu par la fiche ; sinon fixée à l'arrivée de la fiche)
        self.cur_ch = self.info.as_ref().filter(|i| i.id == id).map(|i| i.ch.clone()).unwrap_or_default();
        self.speed = if self.cur_ch.is_empty() { 1.0 } else { let c = self.cur_ch.clone(); self.chan_speed(&c) };
        // écran de fin : éléments demandés au serveur (affichés sur les dernières secondes)
        self.es.clear();
        self.ended = false;
        self.es_nav = false;
        self.es_paused = false;
        self.upnext = None;
        self.up_skip = None;
        if !it.live && !self.reel {
            yt::fetch_endscreen(&self.c, id);
        }
        if it.live || dur == 0 {
            crate::set_speed(1.0);
        } else {
            crate::set_speed(self.speed);
        }
        if self.reel {
            let (x, y, w, h) = self.reel_rect();
            crate::jv::vr(x as i32, y as i32, w as i32, h as i32, 0);
        }
        self.sg = None;
        self.asg.snap(0.0);
        self.agr.snap(0.0);
        if self.sugg_for.as_deref() != Some(id) {
            self.sugg.clear();
            self.sugg_auto = None;
            self.sugg_for = Some(id.to_owned());
            yt::fetch_next(&self.c, id);
        }
        self.show_ov();
        self.ov_until = Instant::now() + Duration::from_secs(3);
        self.aov.snap(0.0);
    }

    fn play(&mut self, id: String, at: Option<(usize, usize)>) {
        // carte masquée (« Pas intéressé ») : OK = Annuler
        if let Some((i, _)) = self.hidden.remove(&id) {
            yt::menu_undo(&self.c, &id, i);
            return;
        }
        // vidéo 4K en cours : on l'arrête et on attend la nouvelle surface avant d'enchaîner
        if self.playing.is_some() && self.big_video() {
            // Short : l'interface ouverte (commentaires, réponses, menu Plus) reste pour le Short suivant
            let (reel, panel, pfocus, sheet, pstack) = (self.reel, self.panel, self.pfocus, self.sheet, self.pstack.clone());
            self.stop_playing();
            self.reel = reel;
            if reel {
                (self.panel, self.pfocus, self.sheet, self.pstack) = (panel, pfocus, sheet, pstack);
            }
        }
        if self.wait_gen.is_some() {
            self.replay = Some((id, at));
            return;
        }
        if let Some((r, t)) = self.res.get(&id).cloned() {
            // valables pour toute la vidéo, à l'heure murale (Instant s'arrête pendant la veille de la TV) ; serveur
            // ancien sans expiration : 5 h
            // 4K mise de côté (mémoire vidéo de la TV) : une résolution 4K gardée est refaite en 1080p
            let hires_ok = self.hires_off.is_none_or(|u| u <= Instant::now()) || r.h.min(r.w) <= 1080;
            if hires_ok && r.valid_for_play().unwrap_or(t.elapsed() < Duration::from_secs(5 * 3600)) {
                crate::l!("lecture {id} (URL déjà résolues)");
                net::note_origin(&self.c.srv, &id, &self.c.dev, &self.caps(), [Some(r.v.as_str()), Some(r.a.as_str())]);
                self.start_play(&id, r.dur, r.v, r.a, at);
                return;
            }
        }
        self.pending_play = Some((id.clone(), at));
        self.resolve(id, true);
    }

    /// Lecture en cours à relancer (adresses refusées, fichier changé chez YouTube, flux abandonné) : résolution
    /// neuve et reprise à la même position. 4 relances au plus en 2 min pour une vidéo (YouTube qui refuse tout :
    /// un message plutôt qu'une boucle) ; vidéo et son qui lâchent ensemble : une seule.
    fn recover(&mut self) {
        let Some(id) = self.playing_id.clone().filter(|_| self.playing.is_some()) else { return };
        let (n, t0) = match &self.recov {
            Some((i, _, _, last)) if *i == id && last.elapsed() < Duration::from_secs(4) => return,
            Some((i, n, t0, _)) if *i == id && t0.elapsed() < Duration::from_secs(120) => (*n, *t0),
            _ => (0, Instant::now()),
        };
        self.recov = Some((id.clone(), n + 1, t0, Instant::now()));
        if n >= 4 {
            if n == 4 {
                self.toast("Lecture interrompue : YouTube refuse cette vidéo pour l'instant");
            }
            return;
        }
        let t = crate::play_pos_ms().unwrap_or(0);
        crate::l!("relance de {id} à {:.1} s ({})", t as f64 / 1000.0, n + 1);
        let (srv, dev, caps) = (self.c.srv.clone(), self.c.dev.clone(), self.caps() + "&fresh=1");
        thread::spawn(move || {
            let mut err = String::new();
            // serveur en cours de redémarrage, Wi-Fi coupé : 1 + 2 + 4 s
            for k in 0..4 {
                match net::resolve(&srv, &id, &dev, &caps) {
                    Ok(r) => return send(Ev::Refetched(id, r, t)),
                    Err(e) => err = e,
                }
                if k < 3 {
                    thread::sleep(Duration::from_millis(1000 << k));
                }
            }
            send(Ev::Err(format!("Lecture interrompue : {err}")));
        });
    }

    fn resolve(&mut self, id: String, go: bool) {
        // seules les vidéos se lisent (pas une chaîne, un jeu ou une playlist sous la sélection)
        if id.len() != 11 {
            return;
        }
        if !go && !self.asked.insert(id.clone()) {
            return;
        }
        let (srv, dev, caps) = (self.c.srv.clone(), self.c.dev.clone(), self.caps());
        thread::spawn(move || match net::resolve(&srv, &id, &dev, &caps) {
            Ok(r) => send(Ev::Resolved(id, r, go)),
            Err(e) if go => send(Ev::Err(format!("Lecture impossible : {e}"))),
            Err(_) => {}
        });
    }

    /// Vidéo précédente / suivante de la rangée d'origine.
    fn adjacent(&mut self, d: isize) {
        let Some((r, c)) = self.playing.as_ref().and_then(|p| p.at) else {
            self.toast("Aucune autre vidéo dans cette rangée");
            return;
        };
        let n = c as isize + d;
        let Some(it) = self.rows().get(r).and_then(|row| if n >= 0 { row.items.get(n as usize) } else { None }).cloned() else {
            self.toast(if d < 0 { "Pas de vidéo précédente" } else { "Pas de vidéo suivante" });
            return;
        };
        if let Some(x) = self.cols.get_mut(r) {
            *x = n as usize;
        }
        self.play(it.id, Some((r, n as usize)));
    }

    /// Avance / recul par la touche : 10 s par appui ; touche maintenue, le pas grandit avec la durée de l'appui
    /// (10 s, puis 30 s, 1 min, 2 min ; au plus 8 pas par seconde), comme l'appli YouTube.
    fn seek_key(&mut self, dir: i64) {
        let now = Instant::now();
        let (t0, applied) = match self.hold {
            // répétition de la même touche (Android répète toutes les ~50 ms tant qu'elle est enfoncée)
            Some((d, t0, last, applied)) if d == dir && now.duration_since(last) < Duration::from_millis(250) => (t0, Some(applied)),
            _ => (now, None),
        };
        let held = now.duration_since(t0);
        if applied.is_some_and(|a| now.duration_since(a) < Duration::from_millis(120)) {
            self.hold = Some((dir, t0, now, applied.unwrap_or(now)));
            return;
        }
        let dur = self.playing.as_ref().map_or(0, |p| if p.live { p.dvr } else { p.dur });
        // pas réglable (Paramètres → « Avance et recul » : 5, 10, 15 ou 30 s) ; touche maintenue : il grandit
        let base = self.pref("seek_step").parse::<i64>().unwrap_or(10).clamp(1, 60) * 1000;
        let step = match held.as_millis() {
            0..=1499 => base,
            1500..=3499 => base.max(30_000),
            3500..=5999 => base.max(60_000),
            _ => base.max(120_000),
        };
        // vidéo courte : le pas reste raisonnable (au plus 1/20 de la durée, jamais moins que le pas réglé)
        let step = if dur > 0 { step.min((dur / 20).max(base)) } else { step };
        self.hold = Some((dir, t0, now, now));
        // arrêt au début d'un chapitre croisé (réglage), sauf quand la touche est maintenue (pas accéléré)
        let d = if step == base && self.pref("seek_chap") != "0" {
            self.chapter_stop(dir * step)
        } else {
            self.seek_grid = None;
            dir * step
        };
        self.seek_by(d);
    }

    /// Avance / recul qui croise le début d'un chapitre : on s'y arrête, puis l'appui suivant reprend le pas
    /// d'origine (3:14 → 3:21 si un chapitre commence à 3:21, puis 3:21 → 3:24).
    fn chapter_stop(&mut self, d: i64) -> i64 {
        let grid = self.seek_grid.take();
        if self.chapters.is_empty() || self.playing.as_ref().is_some_and(|p| p.live) {
            return d;
        }
        let base = self.seek.map(|s| s.0).or_else(|| self.recent_seek()).or_else(crate::play_pos_ms).unwrap_or(0);
        let t = match grid {
            Some((g, sg)) if sg == d.signum() && (g - base) * sg > 0 => g,
            _ => base + d,
        };
        let c = if d > 0 {
            self.chapters.iter().map(|c| c.0).find(|&c| c > base + 300 && c < t)
        } else {
            self.chapters.iter().rev().map(|c| c.0).find(|&c| c < base - 300 && c > t)
        };
        match c {
            Some(c) => {
                self.seek_grid = Some((t, d.signum()));
                c - base
            }
            None => t - base,
        }
    }

    fn seek_by(&mut self, d: i64) {
        if let Some(p) = self.playing.as_ref().filter(|p| p.live) {
            if p.dvr <= 0 {
                self.toast("Ce direct ne permet pas de revenir en arrière");
                return;
            }
            let Some(edge) = crate::live_edge_ms() else { return };
            let (seg, lo) = (p.seg, self.live_lo(edge));
            // i64::MAX : bord du direct
            let base = self.seek.map(|s| s.0).or_else(|| self.recent_seek()).or_else(crate::play_pos_ms).unwrap_or(edge).min(edge);
            let t = (base + d).max(lo);
            let t = if t >= edge - seg - 2000 { i64::MAX } else { t };
            self.seek = Some((t, Instant::now()));
            return;
        }
        // appuis cumulés, recherche lancée 600 ms après le dernier (comme l'appli TV)
        let base = self.seek.map(|s| s.0).or_else(|| self.recent_seek()).or_else(crate::play_pos_ms).unwrap_or(0);
        let dur = self.playing.as_ref().map_or(i64::MAX, |p| p.dur.max(2000));
        self.seek = Some(((base + d).clamp(0, dur - 1000), Instant::now()));
    }

    /// Position du curseur pendant son glissement : sortie douce (cubique) en 200 ms vers la dernière cible.
    fn aseek_v(&self) -> f32 {
        let u = (self.aseek_t0.elapsed().as_secs_f32() / 0.2).min(1.0);
        let e = 1.0 - (1.0 - u).powi(3);
        self.aseek_from + (self.aseek_to - self.aseek_from) * e
    }

    /// Rangée des chapitres affichée : avance rapide arrêtée depuis 1 s (sans OK), ou chapitres parcourus (Haut).
    pub(super) fn strip_shown(&self) -> bool {
        self.seek_wait && self.scrub_min && !self.chapters.is_empty() && (self.chap_nav.is_some() || self.seek.is_some_and(|s| s.1.elapsed() >= Duration::from_millis(500)))
    }

    /// Applique la position choisie (avance rapide, chapitre, moment fort).
    fn do_seek(&mut self) {
        let chap = self.chap_nav.take().is_some();
        let Some((t, _)) = self.seek.take() else { return };
        // avance rapide aux flèches (pas de 10 s) : calée sur l'image clé la plus proche, à 3 s au plus (fragments
        // de ~5 s : presque toujours ; sinon jusqu'à 2,5 s d'images à décoder avant d'afficher) ; les
        // chapitres et le moment fort restent précis
        let t = if std::mem::take(&mut self.seek_snap) && t != i64::MAX && !chap && self.playing.as_ref().is_some_and(|p| !p.live) {
            crate::play::key_near(t * 1000, 3_000_000).map_or(t, |k| k / 1000)
        } else {
            t
        };
        if self.hist_id.is_some() && t != i64::MAX {
            let p = self.paused;
            self.hist_send(p);
            self.hist_seg = Some(t as f64 / 1000.0);
        }
        self.seek_wait = false;
        self.seek_grid = None;
        self.seek_pause = false;
        let edge = crate::live_edge_ms().unwrap_or(0);
        self.seek_last = Some((if t == i64::MAX { edge - self.playing.as_ref().map_or(0, |p| p.seg) } else { t }, Instant::now()));
        if let Some(seg) = self.playing.as_ref().filter(|p| p.live).map(|p| p.seg) {
            // retour au direct alors qu'on y est déjà : rien à recharger
            let at_live = self.live_lag().1;
            if t != i64::MAX || !at_live {
                crate::play_live_seek(if t == i64::MAX { None } else { Some(t) }, seg);
            }
        } else if !crate::play_seek(t) {
            self.toast("Recherche impossible sur cette vidéo");
        }
        self.paused = false;
    }

    /// Avance rapide aux flèches annulée (Retour) : la vidéo reprend là où elle était.
    fn cancel_seek(&mut self) {
        // le curseur revient à sa place en glissant (≈ 150 ms, comme YouTube)
        if self.aseek_on {
            self.aret = Some((self.aseek_v(), Instant::now()));
        }
        self.chap_nav = None;
        self.seek = None;
        self.seek_snap = false;
        self.seek_grid = None;
        self.seek_wait = false;
        if std::mem::take(&mut self.seek_pause) && self.paused {
            self.paused = crate::play_pause();
        }
    }

    /// Position affichée : celle qu'on vient de choisir tant que la vidéo ne l'a pas rejointe (chargement), pour
    /// que la barre ne revienne pas un instant à l'ancienne position.
    fn shown_pos(&self) -> Option<i64> {
        let real = crate::play_pos_ms();
        if let Some((t, at)) = self.seek_last {
            if at.elapsed() < Duration::from_secs(15) && real.is_none_or(|r| (r - t).abs() > 2500) {
                return Some(t);
            }
        }
        real
    }

    /// Position d'une recherche lancée il y a moins de 2 s (l'horloge peut encore donner l'ancienne position).
    fn recent_seek(&self) -> Option<i64> {
        self.seek_last.filter(|s| s.1.elapsed() < Duration::from_secs(2)).map(|s| s.0 + if self.paused { 0 } else { s.1.elapsed().as_millis() as i64 })
    }

    /// Début de la fenêtre de retour en arrière d'un direct (heure média, ms), avec une marge.
    fn live_lo(&self, edge: i64) -> i64 {
        let p = self.playing.as_ref();
        let (dvr, seg) = p.map_or((0, 5000), |p| (p.dvr, p.seg));
        if edge > dvr { edge - dvr + 4 * seg + 10_000 } else { 0 }
    }

    /// Retard sur le direct (ms) et « au direct » (retard normal du bord du direct).
    fn live_lag(&self) -> (i64, bool) {
        let seg = self.playing.as_ref().map_or(5000, |p| p.seg);
        let Some(edge) = crate::live_edge_ms() else { return (0, true) };
        let pos = match self.seek.map(|s| s.0) {
            Some(i64::MAX) => return (0, true),
            Some(t) => t,
            None => crate::play_pos_ms().unwrap_or(edge),
        };
        let lag = (edge - pos).max(0);
        (lag, lag < 2 * seg + 6000)
    }

    /// Ouvre une section du menu (indice de RAIL).
    fn open_section(&mut self, id: usize) {
        self.from_reel = false;
        // Shorts encore en chargement (menu passé dessus) : on les oublie, sinon ils s'affichent à leur arrivée
        // par-dessus la rubrique choisie
        if id != 2 && self.reel && self.playing.is_none() {
            self.reel = false;
            self.rlist.clear();
        }
        self.search_back = None;
        self.hbar = 0;
        self.rail_acct = false;
        match id {
            0 => self.open_search_at(false),
            2 => self.open_shorts(),
            R_LIB => self.open_library(),
            R_SET => self.open_settings(),
            R_UPD => self.open_update(),
            5..=10 | R_HIST | R_WL | R_PL => {
                if let Some(b) = sec_browse(id) {
                    self.open_topic(b);
                }
            }
            R_HOME | R_SUBS => {
                let tab = if id == R_HOME { 0 } else { 1 };
                let changed = self.tab != tab;
                self.tab = tab;
                self.rail = false;
                if changed {
                    self.reset_focus();
                }
            }
            _ => {}
        }
    }

    /// Survol d'une entrée du menu : sa page s'affiche à droite, le menu reste ouvert (Shorts : rien, c'est un lecteur).
    fn preview_section(&mut self) {
        let id = self.ri;
        // Shorts quittés : la rubrique survolée est affichée (même si c'est celle d'avant, déjà dessous) ; son
        // icône se remplit à la place de celle des Shorts
        if id != 2 {
            self.from_reel = false;
        }
        if id == 2 {
            if !self.reel {
                self.open_shorts();
            }
            self.rail = true;
            return;
        }
        // menu reparti des Shorts encore en chargement (retour sur la rubrique déjà affichée compris)
        if self.reel && self.playing.is_none() {
            self.reel = false;
            self.rlist.clear();
        }
        if self.rail_here() == id && self.tab != 3 || (id == 0 && self.tab == 3) {
            return;
        }
        self.open_section(id);
        self.rail = true;
    }

    /// Squelette de chargement (mise en page attendue, gris qui pulse doucement), après un seuil :
    /// une page qui arrive vite n'en montre jamais.
    fn skel_alpha(&self) -> f32 {
        self.empty_since.map_or(0.0, |s| ((s.elapsed().as_secs_f32() - 0.35) / 0.25).clamp(0.0, 1.0))
    }

    fn draw_skeleton(&self, gl: &mut Gl, x0: f32, ty: f32, sc0: f32, rows: usize) {
        let a = self.skel_alpha();
        if a <= 0.0 {
            return;
        }
        let t = self.empty_since.map_or(0.0, |s| s.elapsed().as_secs_f32());
        let k = 0.5 + 0.5 * (t * std::f32::consts::TAU / 1.4).sin();
        let g = 0.13 + 0.045 * k;
        let c = [g, g, g, a];
        let mut y = ty;
        for r in 0..rows {
            let sc = if r == 0 { sc0 } else { sc0.min(SMALL) };
            let (w, h) = (CW * sc, CH * sc);
            gl.rrect(x0, y - 26.0, 320.0, 30.0, 10.0, c);
            let mut x = x0;
            while x < gl.w {
                gl.rrect(x, y + 37.0, w, h, RAD, c);
                gl.rrect(x, y + 37.0 + h + 26.0, w * 0.86, 30.0, 10.0, c);
                gl.rrect(x, y + 37.0 + h + 72.0, w * 0.5, 24.0, 10.0, c);
                x += w + GAP;
            }
            y += PITCH - CH * (1.0 - sc);
        }
    }

    /// Entrée du menu de la page affichée (rubrique comprise : Retour depuis Podcasts revient sur Podcasts).
    fn rail_here(&self) -> usize {
        match self.tab {
            1 => R_SUBS,
            3 => 0,
            5 => R_SET,
            6 => R_UPD,
            4 => {
                let b = self.lstack.first().map(|p| p.b.clone()).unwrap_or_default();
                (0..R_SET).find(|i| sec_browse(*i) == Some(b.as_str())).unwrap_or(R_LIB)
            }
            _ => R_HOME,
        }
    }

    /// Écran de départ (menu, ou page vide pendant le chargement) : Retour y ferme l'appli.
    fn at_root(&self) -> bool {
        let adding = self.login.is_some() && profiles(&self.c).len() > 1;
        // écran de liaison (étape 2 ou Paramètres) : Retour le ferme, l'appli reste ouverte
        !adding && !self.link_scr && self.playing.is_none() && ((self.rows().is_empty() && !matches!(self.tab, 2 | 3 | 4) && self.sub_q.is_empty()) || (self.rail && self.def_on))
    }

    /// Premier appui sur Retour fait il y a moins de 3 s (durée du message) (réglages « deux appuis »).
    fn back_armed(&self) -> bool {
        self.back_at.is_some_and(|t| t.elapsed() < Duration::from_secs(3))
    }

    /// Surface vidéo recréée : sa file de tampons garde la mémoire 4K du décodeur précédent, et la TV
    /// n'en a pas assez pour un second décodeur 4K. Les lectures attendent la nouvelle surface.
    fn fresh_surface(&mut self) {
        if self.wait_gen.is_none() {
            self.wait_gen = Some(crate::surf_gen());
            crate::jv::vre();
        }
    }

    fn big_video(&self) -> bool {
        // 4K : petit côté au-delà de 1080 (un Short vertical 1080×1920 n'en est pas un)
        self.playing_id.as_ref().and_then(|id| self.res.get(id)).is_some_and(|r| r.0.h.min(r.0.w) > 1080)
    }

    fn stop_playing(&mut self) {
        // chat du direct arrêté
        if self.chat_for.take().is_some() {
            yt::chat_stop();
            self.chat.clear();
        }
        // SponsorBlock : son rétabli, fenêtre fermée
        if self.sb_muted {
            self.sb_muted = false;
            crate::set_mute(false);
        }
        self.sb_prompt = None;
        // historique : dernière position regardée
        if self.hist_id.is_some() {
            self.hist_final = true;
            self.hist_send(true);
            self.hist_id = None;
        }
        self.note_pos(false);
        self.save_pos();
        self.watch_next();
        let big = self.playing.is_some() && self.big_video();
        crate::play_stop();
        self.stopped_at = Instant::now();
        if big {
            self.fresh_surface();
        }
        self.full_video();
        self.playing = None;
        self.paused = false;
        self.panel = 0;
        self.prepared = None; // le décodeur préparé a servi : à refaire pour la carte sélectionnée
        self.chapters.clear();
        self.heat.clear();
        self.es_nav = false;
        self.es_paused = false;
        self.es.clear();
        self.ended = false;
        self.upnext = None;
    }

    fn key(&mut self, k: i32) -> bool {
        self.last_input = Instant::now();
        // économiseur affiché : la touche le ferme seulement
        if self.saver.take().is_some() {
            return true;
        }
        if self.sed.as_ref().is_some_and(|e| e.onb) {
            return self.key_sed(k);
        }
        if self.pin.is_some() {
            return self.key_pin(k);
        }
        if self.acct_panel.is_some() {
            return self.key_acct_panel(k);
        }
        if self.picker.is_some() {
            return self.key_picker(k);
        }
        // « deux appuis pour quitter » : le premier Retour prévient (le second ferme l'appli, côté Android)
        if matches!(k, 4 | 111) && self.at_root() && self.pref("exit2") == "1" {
            self.back_at = Some(Instant::now());
            self.toast("Appuyez de nouveau sur Retour pour quitter l'application");
            return true;
        }
        if matches!(k, 84 | 231) && self.playing.is_none() {
            self.open_search();
            self.start_voice();
            return true;
        }
        if self.confirm.is_some() {
            return self.key_confirm(k);
        }
        // écran de liaison (Paramètres, ou étape 2 après l'ajout du compte) : OK nouveau code, Retour ferme
        if self.link_scr {
            return self.key_settings(k);
        }
        // écran d'ajout du compte : OK génère un nouveau code (et QR code)
        if self.login.is_some() && self.rows().is_empty() && matches!(k, 23 | 66 | 96) {
            self.login_qr = None;
            if let Some(l) = self.login.as_mut() {
                l.0.clear();
            }
            yt::login_new(&self.c);
            return true;
        }
        // écran de code pendant l'ajout d'un compte : Retour annule l'ajout
        if self.login.is_some() && self.rows().is_empty() && matches!(k, 4 | 111) && profiles(&self.c).len() > 1 {
            self.cancel_add();
            return true;
        }
        if self.menu.is_some() {
            return self.key_menu(k);
        }
        if self.playing.is_some() || (self.reel && (self.replay.is_some() || self.pending_play.is_some())) {
            return self.key_play(k);
        }
        // accueil vide d'un compte neuf : OK lance la recherche (comme le bouton de YouTube)
        if matches!(k, 23 | 66 | 96) && self.tab == 0 && !self.rail && self.hbar == 0 && self.home.is_empty() && self.home_nudge.is_some() && self.playing.is_none() {
            self.open_search();
            return true;
        }
        let n = self.rows().len();
        if self.tab == 2 {
            return self.key_channel(k);
        }
        if self.tab == 1 && self.spage.is_some() && !self.rail {
            return self.key_subs(k);
        }
        if self.tab == 3 && !self.rail {
            return self.key_search(k);
        }
        if self.tab == 4 && !self.rail {
            return self.key_lib(k);
        }
        if self.tab == 5 && !self.rail {
            return self.key_settings(k);
        }
        if self.tab == 6 && !self.rail {
            return self.key_update(k);
        }
        if self.rail {
            // compte (au-dessus de la première entrée) : « Qui regarde ? » s'affiche à droite
            if self.rail_acct {
                match k {
                    20 => self.rail_acct = false,
                    22 | 23 | 66 | 96 => self.open_picker(false),
                    // compte par défaut : Retour ferme l'appli (côté Android), sans « Qui regarde ? »
                    4 | 111 if self.def_on => {}
                    4 | 111 => {
                        self.rail_acct = false;
                        self.open_picker(true);
                    }
                    _ => {}
                }
                return true;
            }
            match k {
                19 | 20 => {
                    let o = self.rail_order();
                    let p = o.iter().position(|x| *x == self.ri).unwrap_or(0);
                    if k == 19 && p == 0 {
                        self.rail_acct = true;
                        self.acct_anim = Some(Instant::now());
                    } else {
                        self.ri = o[if k == 19 { p - 1 } else { (p + 1).min(o.len() - 1) }];
                        self.rail_hover = Some(Instant::now());
                    }
                }
                22 => self.rail = false,
                // Retour sur le menu : « Qui regarde ? » en plein écran (comme l'appli TV) ; Retour y ferme l'appli
                4 | 111 if self.def_on => {}
                4 | 111 => self.open_picker(true),
                // section déjà affichée par le survol : OK replie le menu et passe au contenu
                23 | 66 | 96 if self.rail_here() == self.ri && self.tab != 3 && self.ri != 2 => {
                    self.rail_hover = None;
                    self.rail = false;
                }
                23 | 66 | 96 => {
                    self.rail_hover = None;
                    self.open_section(self.ri);
                }
                _ => return false,
            }
            return true;
        }
        if n == 0 {
            // page vide (Abonnements sans abonnement…) : gauche ou Retour ouvrent le menu
            if matches!(k, 21 | 4 | 111) && matches!(self.tab, 0 | 1) {
                self.rail = true;
                self.ri = self.rail_here();
                return true;
            }
            return false;
        }
        // haut de l'accueil : micro et barre de recherche (comme l'appli TV)
        if self.hbar > 0 {
            match k {
                20 | 4 | 111 => self.hbar = 0,
                21 if self.hbar == 2 => self.hbar = 1,
                21 => {
                    self.hbar = 0;
                    self.rail = true;
                    self.ri = self.rail_here();
                }
                22 => self.hbar = 2,
                23 | 66 | 96 => {
                    let mic = self.hbar == 1;
                    self.hbar = 0;
                    self.search_back = Some((self.tab, self.r, self.cols.clone()));
                    self.open_search();
                    if mic {
                        self.start_voice();
                    }
                }
                _ => {}
            }
            return true;
        }
        let c = self.cols.get(self.r).copied().unwrap_or(0);
        let len = self.rows()[self.r].items.len();
        match k {
            19 if self.r > 0 => self.r -= 1,
            19 if self.tab == 0 => self.hbar = 1,
            20 if self.r + 1 < n => self.r += 1,
            21 if c > 0 => self.cols[self.r] = c - 1,
            21 | 4 | 111 => {
                self.rail = true;
                self.rail_acct = false;
                self.ri = self.rail_here();
            }
            22 if c + 1 < len => self.cols[self.r] = c + 1,
            23 | 66 | 96 | 85 | 126 => {
                if let Some(id) = self.cur().map(|x| x.id.clone()) {
                    if id.len() == 24 && id.starts_with("UC") {
                        // « Vos chaînes préférées » : page de la chaîne
                        self.open_channel(&id);
                    } else if self.tab == 0 && self.cur().is_some_and(|x| x.short) {
                        // rangée « Shorts » de l'accueil : lecteur de Shorts sur cette rangée
                        self.open_reel_from_row();
                    } else {
                        let at = Some((self.r, c));
                        self.play(id, at);
                    }
                }
            }
            _ => return false,
        }
        self.focus_at = Instant::now();
        true
    }

    fn sync_thumbs(&mut self, gl: &Gl, tx: &Sender<String>) {
        if self.flush_tex {
            self.flush_tex = false;
            for t in self.tex.values() {
                gl.tex_free(*t);
            }
            self.tex.clear();
            self.want.clear();
        }
        let rows = self.rows();
        let mut need: Vec<String> = Vec::new();
        let mut keep: HashSet<String> = HashSet::new();
        // liste verticale d'une playlist : une vidéo par rangée, on en prépare davantage
        let ahead = if self.tab == 4 && self.lstack.last().is_some_and(|p| p.b.starts_with("VL")) { 8 } else { 3 };
        for k in self.r.saturating_sub(1)..(self.r + ahead).min(rows.len()) {
            let c = self.cols.get(k).copied().unwrap_or(0);
            let it = &rows[k].items;
            // grille fixe (cartes immobiles) : toute la rangée est à l'écran
            let (j0, j1) = if self.grid_nav() { (0, it.len()) } else { (c.saturating_sub(2), (c + 5).min(it.len())) };
            for j in j0..j1 {
                let vertical = self.tab != 1 || self.spage.is_some();
                let key = if it[j].id.starts_with("VL") || (it[j].th.starts_with("http") && it[j].badges.contains("MIX")) {
                    it[j].th.clone()
                } else if (vertical && it[j].short) || it[j].badges.starts_with("REEL") {
                    format!("s/{}", it[j].id)
                } else {
                    it[j].id.clone()
                };
                if key.is_empty() || it[j].id.starts_with("FE") {
                    continue;
                }
                keep.insert(key.clone());
                // d'abord ce qui est à l'écran
                if (k == self.r || k == self.r + 1) && j >= c && j < c + 3 {
                    need.insert(0, key);
                } else {
                    need.push(key);
                }
            }
        }
        // playlist / mix ouvert : les 4 premières miniatures forment la mosaïque de gauche, gardées même en
        // descendant dans la liste (elles disparaissaient une à une)
        if self.tab == 4 && self.lstack.last().is_some_and(|p| p.b.starts_with("VL")) {
            for it in rows.iter().flat_map(|r| r.items.iter()).take(4) {
                keep.insert(it.id.clone());
                need.push(it.id.clone());
            }
        }
        if self.reel {
            for id in self.rlist.iter().skip(self.ridx.saturating_sub(1)).take(4) {
                keep.insert(format!("s/{id}"));
                need.insert(0, format!("s/{id}"));
            }
        }
        if self.playing.is_some() {
            let r = self.sg.map_or(0, |s| s.0);
            for (j, it) in self.sugg.iter().enumerate().skip(r.saturating_sub(1) * 3).take(12) {
                keep.insert(it.id.clone());
                if j / 3 == r {
                    need.insert(0, it.id.clone());
                } else {
                    need.push(it.id.clone());
                }
            }
        }
        if self.playing.is_some() {
            // écran de fin : miniatures des éléments et de la vidéo suivante
            for e in self.es.iter().filter(|e| e.kind != 2) {
                keep.insert(e.id.clone());
                need.insert(0, e.id.clone());
            }
            if let Some((it, ..)) = &self.upnext {
                keep.insert(it.id.clone());
                need.insert(0, it.id.clone());
            }
        }
        need.retain(|id| !(id.len() == 24 && id.starts_with("UC")));
        // SponsorBlock : vidéos entièrement sponsorisées parmi les cartes proches (pastille sur la miniature)
        if self.sbv_any() {
            let mut ask: Vec<String> = keep.iter().map(|k| k.trim_start_matches("s/").to_owned()).chain(self.playing_id.clone()).filter(|i| i.len() == 11 && !i.contains('/')).filter(|i| !self.sbf.contains_key(i) && !self.sbf_asked.contains(i)).collect();
            ask.sort();
            ask.dedup();
            if !ask.is_empty() {
                self.sbf_asked.extend(ask.iter().cloned());
                yt::fetch_sbfull(&self.c, ask);
            }
        }
        for id in need {
            if self.thumb_retry.get(&id).is_some_and(|(t, n)| t.elapsed() < Duration::from_secs((1u64 << (*n - 1).min(6)).min(60))) {
                continue;
            }
            if !self.tex.contains_key(&id) && self.want.insert(id.clone()) {
                let _ = tx.send(id);
            }
        }
        self.tex.retain(|id, t| {
            let k = keep.contains(id);
            if !k {
                gl.tex_free(*t);
            }
            k
        });
    }

    // ---------- dessin ----------
    /// Ajout du compte (connexion Google par code) : même écran que la connexion de l'appli TV, étape 1 sur 2
    /// (l'étape 2, la liaison de la session web, s'ouvre ensuite toute seule).
    fn draw_login(&self, gl: &mut Gl) {
        let (code, url) = self.login.clone().unwrap_or_default();
        let host = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_end_matches('/').to_owned();
        let foot = if profiles(&self.c).len() > 1 { "Ajout d'un compte" } else { "" };
        // reconnexion pour déverrouiller un compte (« Besoin d'aide ? »)
        let unlock = read_unlock(&self.c).map(|u| u.2);
        let desc = match &unlock {
            Some(n) => format!("Connectez-vous avec le compte « {n} » pour retirer son code de verrouillage. Avec un autre compte, il sera ajouté à cette TV."),
            None => "En utilisant votre propre compte, vous retrouverez toutes les vidéos et chaînes qui vous plaisent, à vous".to_owned(),
        };
        self.draw_pair(
            gl,
            yt::Pair {
                step: if unlock.is_some() { "" } else { "Étape 1 sur 2" },
                title: if unlock.is_some() { "Déverrouiller votre compte" } else { "Ajouter votre compte Google" },
                desc: &desc,
                status: "",
                foot,
                qr: self.login_qr.as_ref(),
                host: if host.is_empty() { "google.com/device" } else { &host },
                code: &code,
                google: true,
            },
        );
    }

    /// Carte vidéo à l'échelle `sc` (1 = rangée sélectionnée, SMALL sinon), mesurée sur l'appli TV :
    /// bordure de sélection 8,5 px #F1F1F1 collée à la miniature, badge de durée 32 px (gras 23) à 12 px des bords,
    /// titre Roboto Bold 36 sur 2 lignes (46 px), chaîne et méta Roboto 24 #AAA juste sous la dernière ligne.
    fn draw_card(&self, gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool, sc: f32) {
        let (w, h) = (CW * sc, CH * sc);
        let pl = it.id.starts_with("VL");
        let mix = it.badges.split(',').any(|b| b == "MIX");
        let audio = it.badges.split(',').any(|b| b == "AUDIO");
        let reel = it.badges.starts_with("REEL");
        if pl || mix {
            // playlist : deux feuillets empilés au-dessus de la couverture
            gl.rrect(x + 24.0, y - 14.0, w - 48.0, 20.0, 8.0, [0.42, 0.42, 0.42, 1.0]);
            gl.rrect(x + 12.0, y - 7.0, w - 24.0, 20.0, 8.0, [0.6, 0.6, 0.6, 1.0]);
        }
        // carte masquée : encart « Vidéo masquée » et bouton « Annuler » (OK)
        if let Some((_, label)) = self.hidden.get(&it.id) {
            gl.rrect(x, y, w, h, RAD, [0.13, 0.13, 0.13, 1.0]);
            gl.ring(x, y, w, h, RAD, 2.0, [1.0, 1.0, 1.0, 0.12]);
            gl.icon(ic::VISIBILITY_OFF, x + w / 2.0, y + h * 0.3, (56.0 * sc) as u16, false, TXT);
            let px = (28.0 * sc) as u16;
            let lw = gl.measure(label, px, 1).min(w - 40.0);
            gl.text(label, x + w / 2.0 - lw / 2.0, y + h * 0.52, px, 1, FOC, w - 40.0);
            let b = "Annuler";
            let bw = gl.measure(b, px, 1) + 56.0 * sc;
            let (bx, by, bh) = (x + w / 2.0 - bw / 2.0, y + h * 0.64, 60.0 * sc);
            gl.rrect(bx, by, bw, bh, bh / 2.0, if foc { FOC } else { [0.25, 0.25, 0.25, 1.0] });
            gl.text(b, bx + 28.0 * sc, by + bh / 2.0 + px as f32 * 0.36, px, 1, if foc { BLACK } else { FOC }, bw);
            if foc {
                gl.ring(x - 8.5, y - 8.5, w + 17.0, h + 17.0, RAD + 8.5, 9.0, FOC);
            }
            return;
        }
        // aperçu : vidéos, et playlists / mix (leur première vidéo)
        if foc && (pl || it.id.len() == 11) {
            *self.foc_card.borrow_mut() = Some((it.id.clone(), x, y, w, h));
        }
        // aperçu en cours sur cette carte : la vidéo remplace la miniature
        if self.pv.as_ref().is_some_and(|p| p.shown && p.id == it.id && (p.rect.0 - x).abs() < 2.0 && (p.rect.1 - y).abs() < 2.0) {
            if reel {
                // Short en 16:9 : fond de sa couleur, la vidéo verticale au centre
                if let Some(&t) = self.tex.get(&format!("s/{}", it.id)) {
                    gl.rimage_uv(t, x, y, w, h, RAD, [0.01, 0.49, 0.015, 0.51]);
                }
                let vw = h * 9.0 / 16.0;
                gl.punch(x + (w - vw) / 2.0, y, vw, h, 0.0);
                let a = self.pv_fade();
                if a > 0.0 {
                    if let Some(&t) = self.tex.get(&format!("s/{}", it.id)) {
                        gl.rimage(t, x + (w - vw) / 2.0, y, vw, h, 0.0, a);
                    }
                }
            } else {
                gl.punch(x, y, w, h, RAD);
                // fondu de la miniature vers la vidéo (première image affichée dessous)
                let a = self.pv_fade();
                if a > 0.0 {
                    if let Some(&t) = self.tex.get(if pl || (mix && it.th.starts_with("http")) { &it.th } else { &it.id }) {
                        gl.rimage(t, x, y, w, h, RAD, a);
                    }
                }
            }
            if foc {
                gl.ring(x - 8.5, y - 8.5, w + 17.0, h + 17.0, RAD + 8.5, 9.0, FOC);
            }
        } else {
            if pl && it.th.contains("no_thumbnail") {
                // playlist vide : fond uni et icône (l'image grise de YouTube est floue en grand)
                gl.rrect(x, y, w, h, RAD, [0.16, 0.16, 0.16, 1.0]);
                gl.icon(ic::PLAYLIST_PLAY, x + w / 2.0, y + h / 2.0, (72.0 * sc) as u16, false, TXT);
            } else {
                if reel {
                    // Short en 16:9 (appli TV) : image verticale centrée sur un fond de sa couleur (bord de
                    // l'image étiré), logo Shorts en bas à droite
                    match self.tex.get(&format!("s/{}", it.id)) {
                        Some(&t) => {
                            // fond uni : un tout petit coin du bord gauche étiré (couleur du décor de l'image)
                            gl.rimage_uv(t, x, y, w, h, RAD, [0.01, 0.49, 0.015, 0.51]);
                            let vw = h * 9.0 / 16.0;
                            gl.image(t, x + (w - vw) / 2.0, y, vw, h, 1.0);
                        }
                        None => gl.rrect(x, y, w, h, RAD, CARD),
                    }
                    // logo : case sombre 36×33 à 12 px des bords (mesuré, même taille sur toutes les cartes)
                    let (bx, by) = (x + w - 48.0, y + h - 45.0);
                    gl.rrect(bx, by, 36.0, 33.0, 6.0, [0.06, 0.08, 0.15, 0.85]);
                    gl.icon(ic::SHORTS, bx + 18.0, by + 16.5, 28, true, FOC);
                } else {
                match self.tex.get(if pl || (mix && it.th.starts_with("http")) { &it.th } else { &it.id }) {
                    Some(&t) => gl.rimage(t, x, y, w, h, RAD, 1.0),
                    None => gl.rrect(x, y, w, h, RAD, CARD),
                }
                }
            }
        }
        let pv = self.pv.as_ref().is_some_and(|p| p.shown && p.id == it.id && (p.rect.0 - x).abs() < 2.0 && (p.rect.1 - y).abs() < 2.0);
        if pv {
            // aperçu : fine barre de progression, comme l'appli YouTube
            if let Some(p) = self.pv.as_ref() {
                let dur = p.res.as_ref().map_or(0, |r| r.dur);
                let pos = crate::play_pos_ms().filter(|t| *t > 0).unwrap_or_else(|| p.shown_at.map_or(0, |t| t.elapsed().as_millis() as i64));
                if dur > 0 {
                    let f = (pos as f32 / dur as f32).clamp(0.0, 1.0);
                    gl.rrect_part(x, y + h - 5.0, w, 5.0, x, y, w, h, RAD, [1.0, 1.0, 1.0, 0.3]);
                    gl.rrect_part(x, y + h - 5.0, w * f, 5.0, x, y, w, h, RAD, [1.0, 0.0, 0.2, 1.0]);
                }
            }
        }
        if !pl && !pv {
            if let Some(Some(cat)) = self.sbf.get(&it.id).filter(|c| c.as_ref().is_some_and(|c| self.sbv_label(c))) {
                self.draw_sb_pill(gl, cat, x + 12.0 * sc, y + 12.0 * sc, sc);
            }
        }
        if it.pct > 0 && !pl && !pv {
            // déjà regardée : barre rouge en bas de la miniature, qui suit ses coins arrondis (comme YouTube)
            gl.rrect_part(x, y + h - 6.0, w, 6.0, x, y, w, h, RAD, [1.0, 1.0, 1.0, 0.3]);
            gl.rrect_part(x, y + h - 6.0, w * it.pct as f32 / 100.0, 6.0, x, y, w, h, RAD, [1.0, 0.0, 0.2, 1.0]);
        }
        if foc && !pv {
            gl.ring(x - 8.5, y - 8.5, w + 17.0, h + 17.0, RAD + 8.5, 9.0, FOC);
        }
        let (label, bg) = if it.live {
            ("EN DIRECT", RED)
        } else if mix {
            ("Mix", [0.0, 0.0, 0.0, 0.65])
        } else if self.pref("c_dur") == "0" {
            ("", [0.0; 4])
        } else {
            (it.dur.as_str(), [0.0, 0.0, 0.0, 0.65])
        };
        let radio = mix || (pl && it.dur == "Mix");
        if !label.is_empty() && !pv {
            // direct : icône « ((•)) » devant « EN DIRECT » ; mix : « ((•)) Mix » ; titre musical : ♪ (appli TV)
            let iw = if pl || it.live || mix || audio { 30.0 } else { 0.0 };
            let bw = gl.measure(label, 23, 2) + 14.0 + iw;
            let (bx, by) = (x + w - 12.0 - bw, y + h - 44.0);
            gl.rrect(bx, by, bw, 32.0, 6.0, bg);
            if it.live || radio {
                gl.icon(ic::SENSORS, bx + 20.0, by + 16.0, 26, false, FOC);
            } else if audio {
                gl.icon(ic::MUSIC_NOTE, bx + 20.0, by + 16.0, 24, false, FOC);
            } else if pl {
                gl.icon(ic::PLAYLIST_PLAY, bx + 20.0, by + 16.0, 26, false, FOC);
            }
            gl.text(label, bx + 7.0 + iw, by + 24.0, 23, 2, FOC, bw);
        }
        let col = if foc { FOC } else { TXT };
        // taille du texte des cartes (réglage) ; plus petit sur les petites cartes (4 par rangée)
        let tz = match self.pref("card_text") {
            "s" => 0.85,
            "l" => 1.15,
            _ => 1.0,
        } * if w < 450.0 { 0.85 } else { 1.0 };
        let (tp, lh) = ((36.0 * tz) as u16, 46.0 * tz);
        let n = gl.text_wrap(&it.title, x, y + h + 61.0 * tz, lh, tp, 2, col, w, 2).max(1);
        let b = y + h + 61.0 * tz + lh * (n - 1) as f32 + 40.0 * tz;
        // pas de chaîne (onglet d'une chaîne) : la 1re ligne est la méta, badges (« 4K ») devant elle (appli TV)
        let bare = it.meta.is_empty() && !it.ch.is_empty() && (it.ch.contains("vues") || it.ch.contains("il y a"));
        let (b, chl) = if bare { (b - 39.0, String::new()) } else { (b, it.ch.clone()) };
        gl.text(&chl, x, b, 24, 0, DIM, w);
        let mut mx = x;
        let nb = if self.pref("c_badge") == "0" { 0 } else { 2 };
        for bd in it.badges.split(',').filter(|s| !s.is_empty() && !matches!(*s, "SQUARE" | "MIX" | "AUDIO" | "GAME" | "REEL")).take(nb) {
            let bw = gl.measure(bd, 20, 2) + 16.0;
            gl.rrect(mx, b + 39.0 - 23.0, bw, 30.0, 4.0, [1.0, 1.0, 1.0, 0.12]);
            gl.text(bd, mx + 8.0, b + 39.0, 20, 2, DIM, bw);
            mx += bw + 8.0;
        }
        // vues / date selon le réglage (« 1,2 M de vues • il y a 3 mois »)
        let meta = match self.pref("c_meta") {
            "none" => String::new(),
            m @ ("views" | "date") => {
                let parts: Vec<&str> = it.meta.split('•').map(str::trim).filter(|s| !s.is_empty()).collect();
                let is_date = |s: &str| s.starts_with("il y a") || s.contains("Diffusé") || s.contains("Premi");
                parts.into_iter().filter(|s| if m == "date" { is_date(s) } else { !is_date(s) }).collect::<Vec<_>>().join(" • ")
            }
            _ => if bare { it.ch.clone() } else { it.meta.clone() },
        };
        gl.text(&meta, mx, b + 39.0, 24, 0, DIM, w - (mx - x));
    }

    fn draw_browse(&mut self, gl: &mut Gl) {
        let subs_page = (self.tab == 1 && self.spage.is_some()) || self.tab >= 4;
        if subs_page {
            let sx = self.arail.v * RAIL_SHIFT;
            if self.tab == 5 {
                self.draw_settings(gl, sx);
            } else if self.tab == 6 {
                self.draw_update(gl, sx);
            } else if self.tab == 4 {
                self.draw_lib(gl, sx);
            } else {
                self.draw_subs(gl, sx);
            }
        }
        let rows = self.rows();
        let t = self.arail.v; // 0 = menu replié, 1 = déplié
        let sx = t * RAIL_SHIFT; // le contenu se décale à droite pour laisser la place au menu
        // rangées : la rangée sélectionnée glisse en haut, chaque rangée glisse jusqu'à sa carte sélectionnée
        let ry = self.ay.v;
        // page de chaîne : l'en-tête occupe le haut tant qu'on est sur la première rangée
        let extra = if self.tab == 2 { 250.0 * (1.0 - ry.min(1.0)) } else { 0.0 };
        // nombre de cartes par rangée (réglage) : taille des cartes de l'accueil et des abonnements
        let dz = match self.pref("density") {
            "2" => 1.2,
            "3" => 0.78,
            "4" => 0.575,
            _ => 1.0,
        };
        let scale = |k: usize| dz * (1.0 - (1.0 - SMALL) * (k as f32 - ry).abs().min(1.0));
        // rangée de chaînes (rondes) ou de Shorts (verticaux) : taille fixe, comme l'appli TV
        // rangée de cartes carrées (YouTube Music) ou de jaquettes de jeux : taille fixe aussi
        let special = |k: usize| rows.get(k).map_or(0, |r| if r.items.iter().any(|x| x.id.len() == 24 && x.id.starts_with("UC") && x.badges != "GAME") { 1 } else if !r.items.is_empty() && r.items.iter().all(|x| x.short) { 2 } else if r.items.iter().any(|x| x.badges == "GAME" || x.badges.split(',').any(|b| b == "SQUARE")) { 3 } else { 0 });
        let pitch = |k: usize| {
            (match special(k) {
                1 | 3 => 656.0,
                2 => 740.0,
                _ => PITCH * dz.max(0.8) - CH * (dz - scale(k)) - CH * (1.0 - dz).max(0.0) * 0.6,
            }) + rows.get(k).map_or(0.0, yt::sub_dy)
        };
        let base = ry.floor().max(0.0) as usize;
        let k0 = base.saturating_sub(1);
        let y_base = TY + extra - (ry - base as f32) * pitch(base);
        let ty_of = |k: usize| {
            if k >= base {
                y_base + (base..k).map(|i| pitch(i)).sum::<f32>()
            } else {
                y_base - (k..base).map(|i| pitch(i)).sum::<f32>()
            }
        };
        let mut later = Vec::new();
        let mut want_icons: Vec<String> = Vec::new();
        for k in k0..(base + 3).min(if subs_page { 0 } else { rows.len() }) {
            let ty = ty_of(k);
            let sc = scale(k);
            if !(-700.0..1300.0).contains(&ty) {
                continue;
            }
            let foc_row = k == self.r && !self.rail && self.hbar == 0;
            if let (Some(u), t) = yt::row_icon(&rows[k].title) {
                self.avatar(gl, u, t, X0 + sx, ty - 38.0, 54.0);
                if !self.avatars.contains_key(u) {
                    want_icons.push(u.to_owned());
                }
            }
            Self::row_title(gl, &rows[k], X0 + sx, ty, foc_row);
            if special(k) != 0 {
                later.push((k, ty, foc_row));
                continue;
            }
            let cf = self.ax.get(k).map_or(0.0, |a| a.v);
            let c = self.cols.get(k).copied().unwrap_or(0);
            let j0 = (cf.floor() as isize - 1).max(0) as usize;
            // petites cartes (3 ou 4 par rangée) : plus de cartes à dessiner à droite
            for j in j0..(cf.floor() as usize + 7).min(rows[k].items.len()) {
                let x = X0 + sx + (j as f32 - cf) * (CW * sc + GAP);
                if x + CW < 0.0 || x > gl.w {
                    continue;
                }
                self.draw_card(gl, &rows[k].items[j], x, ty + 37.0 + yt::sub_dy(&rows[k]), foc_row && j == c, sc);
            }
        }
        let empty = rows.is_empty();
        for u in want_icons {
            self.want_img_sized(&u, 88, 88);
        }
        for (k, ty, foc_row) in later {
            self.draw_row_items(gl, k, X0 + sx, ty, foc_row);
        }
        // décorations festives : juste après les cartes, donc sous le bandeau du haut et le menu de gauche
        if !subs_page {
            self.draw_deco(gl);
        }
        if empty && self.tab == 1 && self.subs_none && !subs_page {
            // aucun abonnement : message au lieu du squelette
            self.draw_empty(gl, (X0 + sx + 1920.0) / 2.0 - 40.0, 600.0, ic::SUBSCRIPTIONS, "Aucun abonnement pour l'instant", "Abonnez-vous à des chaînes : leurs nouvelles vidéos s'afficheront ici.");
        } else if let (true, 0, false, Some((t, d))) = (empty, self.tab, subs_page, &self.home_nudge) {
            // compte neuf : YouTube ne propose encore rien (« Faites des recherches pour commencer »)
            self.draw_empty(gl, (X0 + sx + 1920.0) / 2.0 - 40.0, 600.0, ic::SEARCH, t, &format!("{d} OK : lancer la recherche."));
        } else if empty && matches!(self.tab, 0 | 1) && !subs_page {
            self.draw_skeleton(gl, X0 + sx, TY, 1.0, 2);
        }
        // bandeau du haut (suit le décalage du contenu) : fond, micro, recherche
        if self.tab != 2 && !subs_page {
        gl.rect(0.0, 0.0, gl.w, 160.0, BG);
        const SB: Rgba = [0.153, 0.153, 0.153, 1.0];
        let hb = if self.tab == 0 && !self.rail { self.hbar } else { 0 };
        // micro, recherche : sélection qui glisse de l'un à l'autre et jusqu'à la vidéo sélectionnée
        let (mr, br) = ([156.0 + sx, 66.0, 72.0, 72.0], [246.0 + sx, 66.0, 630.0, 72.0]);
        gl.circle(192.0 + sx, 102.0, 36.0, SB);
        gl.rrect(br[0], br[1], br[2], br[3], 36.0, SB);
        let btn = match hb {
            1 => Some((mr, 36.0)),
            2 => Some((br, 36.0)),
            _ => None,
        };
        let hl = if self.rail { None } else { self.top_glide(gl, 1, btn) };
        gl.icon(ic::MIC, 192.0 + sx, 101.0, 42, false, mix(FOC, BLACK, yt::cover_k(hl, mr)));
        gl.text(if hb == 1 { "Recherche vocale" } else { "Rechercher" }, 278.0 + sx, 114.0, 36, 2, mix(if hb == 1 { FOC } else { TXT }, BLACK, yt::cover_k(hl, br)), 560.0);
        if let Some(e) = &self.home_err {
            if self.tab == 0 {
                gl.text(e, 940.0 + sx, 112.0, 22, 0, [0.9, 0.5, 0.4, 1.0], 900.0);
            }
        }
        }
        // page « Vidéos » / « Playlists » d'une chaîne : pas de menu de gauche (appli TV)
        // page « Vidéos » / « Playlists » d'une chaîne, sous-page de la Bibliothèque : pas de menu de gauche
        // sous-écran de recherche des Abonnements (chaînes filtrées) : pas de menu de gauche non plus
        if !(self.tab == 4 && (self.chan_tab_ret.is_some() || self.lib_sub() || self.lstack.last().is_some_and(|p| p.b.starts_with("VL")))) && !(self.tab == 1 && !self.sub_q.is_empty()) {
            self.draw_rail(gl);
        }
        self.draw_toast(gl, 980.0);
        self.draw_confirm(gl);
        self.draw_menu(gl);
        gl.present(BG);
    }

    /// Menu de gauche (replié : icônes ; déplié : libellés), commun à toutes les pages.
    pub(super) fn draw_rail(&mut self, gl: &mut Gl) {
        // le menu ne suit pas l'animation d'entrée de la page
        let (ga, gx) = (gl.alpha, gl.ox);
        gl.alpha = 1.0;
        gl.ox = 0.0;
        self.draw_rail_in(gl);
        gl.alpha = ga;
        gl.ox = gx;
    }

    fn draw_rail_in(&mut self, gl: &mut Gl) {
        // Bibliothèque : ses cases occupent le haut de l'écran, pas d'horloge par-dessus
        let lib = self.tab == 4 && self.lstack.last().is_some_and(|p| p.b == "FElibrary");
        // rubrique Musique : logo « Music » en haut à droite (appli TV), à la place de l'horloge
        let music = self.tab == 4 && self.lstack.len() == 1 && self.lstack[0].b == "FEtopics_music";
        // Abonnements, chaîne affichée (liste masquée) : « Accéder à la chaîne » à la place de l'horloge
        let subch = self.tab == 1 && self.asl.v > 0.0 && self.spage.as_ref().and_then(|p| p.list.get(self.ssel)).is_some_and(|e| e.kind == 1 && self.shead.contains_key(&e.tok));
        let clock = matches!(self.pref("clock"), "1" | "2" | "3") && !lib && !music && !subch;
        if music {
            let t = self.music_logo(gl);
            gl.image(t, 1648.0, 70.0, 168.0, 64.0, 1.0);
        } else if clock {
            self.draw_clock(gl, 1860.0, 118.0, false);
        }
        // logo d'Ultimate Smart Tube en haut à droite (place du logo YouTube de l'appli TV : bord droit 1816,
        // centré sur la barre de recherche) ; horloge affichée : juste à sa gauche
        let logo_here = !self.reel && !music && (self.tab == 0 || (self.tab == 1 && self.spage.is_none()) || self.on_topic());
        if logo_here {
            let right = if clock {
                let (h, m) = yt::local_hm();
                1860.0 - gl.measure(&format!("{h:02}:{m:02}"), 44, 1) - 40.0
            } else {
                1816.0
            };
            let t = self.logo(gl, true);
            gl.image_rgba(t, right - 195.0, 70.0, 195.0, 64.0, 1.0);
        }
        let t = self.arail.v;
        let sx = t * RAIL_SHIFT;
        // menu de gauche : sa largeur suit l'animation, les libellés apparaissent en fondu
        // Shorts (même en chargement) : menu transparent sur le voile sombre, pas de fond gris
        if !self.reel {
            gl.rect(0.0, 0.0, 140.0 + sx, gl.h, BG);
        }
        if let Some(id) = self.me.as_ref().map(|m| m.0.clone()) {
            self.want_avatar(&id);
        }
        let me = self.me.as_ref();
        let acct_sel = self.rail && self.rail_acct;
        // fond de la sélection (calculé plus bas, il glisse aussi jusqu'au compte)
        let order = self.rail_order();
        let (n, sep) = (order.len(), rail_sep(&order));
        let rp = order.iter().position(|x| *x == self.ri).unwrap_or(0);
        // replié : fenêtre de 8 entrées autour de la rubrique ouverte (comme l'appli TV, Sport reste visible)
        let here = self.rail_here();
        let act = order.iter().position(|x| *x == here).unwrap_or(0);
        let nb = n.saturating_sub(2);
        let w0 = if act < nb { act.saturating_sub(7).min(nb.saturating_sub(8)) } else { 0 };
        // déplié : la liste défile (en glissant) pour garder l'entrée sélectionnée à l'écran (Paramètres)
        let scr_to = if acct_sel { 0.0 } else { (rail_y(rp, n, sep, 1.0, w0) - 1010.0).max(0.0) };
        if t < 0.3 {
            self.arscr.snap(scr_to);
        } else {
            self.arscr.set(scr_to);
        }
        let scroll = self.arscr.v * t;
        let ty = if acct_sel { 102.0 } else { rail_y(rp, n, sep, t, w0) - scr_to * t };
        if t < 0.3 || self.arsel.v == 0.0 {
            self.arsel.snap(ty);
        } else {
            self.arsel.set(ty);
        }
        let sy = self.arsel.v;
        if t > 0.01 {
            gl.alpha = t;
            gl.rrect(33.0, sy - 38.0, 108.0 + 336.0 * t, 76.0, 16.0, FOC);
            gl.alpha = 1.0;
        }
        match me.and_then(|m| self.avatars.get(&m.0)) {
            Some(&tx) => gl.rimage(tx, 51.0, 75.0, 54.0, 54.0, 27.0, 1.0),
            None => {
                gl.circle(78.0, 102.0, 27.0, [0.25, 0.25, 0.55, 1.0]);
                let l = me.and_then(|m| m.1.chars().next()).unwrap_or('U').to_uppercase().to_string();
                let lw = gl.measure(&l, 28, 1);
                gl.text(&l, 78.0 - lw / 2.0, 112.0, 28, 1, WHITE, 40.0);
            }
        }
        if t > 0.01 {
            gl.alpha = t;
            let over = (1.0 - (102.0 - sy).abs() / 60.0).clamp(0.0, 1.0);
            gl.text(me.map_or("", |m| m.1.as_str()), 122.0, 112.0, 30, 1, mix(FOC, BLACK, over), 330.0);
            gl.alpha = 1.0;
        }
        for (i, &id) in order.iter().enumerate() {
            let (label, icon) = RAIL[id];
            let y = rail_y(i, n, sep, t, w0) - scroll;
            // replié : seules 8 entrées ont la place (Mise à jour et Paramètres en bas)
            let a = if (i < w0 || i >= w0 + 8) && i + 2 < n { t } else { 1.0 };
            if a <= 0.01 || y > 1100.0 || y < 150.0 {
                continue;
            }
            gl.alpha = a;
            // Shorts ouverts : seule leur icône est pleine (l'onglet d'avant reste dessous)
            let active = if self.reel || self.from_reel { id == 2 } else { (id == R_HOME && self.tab == 0) || (id == R_SUBS && self.tab == 1) || (id == 0 && self.tab == 3) || (id == R_SET && self.tab == 5) || (id == R_UPD && self.tab == 6)
                || (self.tab == 4 && self.lstack.first().is_some_and(|p| sec_browse(id) == Some(p.b.as_str()))) };
            // texte noir sur le fond blanc, à mesure qu'il passe dessous
            let over = if t > 0.01 { (1.0 - (y - sy).abs() / 60.0).clamp(0.0, 1.0) } else { 0.0 };
            let c = mix(FOC, BLACK, t * over);
            gl.icon(icon, 78.0, y, 42, active, c);
            // mise à jour disponible : pastille rouge en haut à droite de l'icône
            if (id == R_UPD && self.update.is_some()) || (id == R_SET && self.web_alert()) {
                gl.circle(97.0, y - 18.0, 8.0, yt::RED_DOT);
            }
            if t > 0.01 {
                gl.alpha = t * a;
                gl.text(label, 122.0, y + 12.0, 30, 1, c, 340.0);
            }
            gl.alpha = 1.0;
        }
        if t > 0.01 {
            gl.alpha = t;
            if let Some(s) = sep {
                gl.rect(33.0, 253.0 + 78.0 * s as f32 - scroll, 444.0, 2.0, [0.25, 0.25, 0.25, 1.0]);
            }
            gl.alpha = 1.0;
        }
    }

    fn draw_toast(&self, gl: &mut Gl, y: f32) {
        if let Some((t, at)) = &self.toast {
            let e = at.elapsed().as_secs_f32();
            if e < 3.0 {
                gl.alpha = (e / 0.15).min(1.0).min((3.0 - e) / 0.3);
                let tw = gl.measure(t, 26, 0) + 48.0;
                gl.rrect(960.0 - tw / 2.0, y, tw, 56.0, 28.0, [0.2, 0.2, 0.2, 0.95]);
                gl.text(t, 984.0 - tw / 2.0, y + 37.0, 26, 0, WHITE, tw);
                gl.alpha = 1.0;
            }
        }
    }

    fn draw_overlay(&mut self, gl: &mut Gl) {
        if self.playing.is_none() {
            return;
        }
        // icône du moment fort (croix directionnelle) chargée d'avance
        let dpad = self.dpad_tex(gl);
        // mode audio seul : réglage automatique tant qu'on n'a pas choisi à la main pour cette vidéo
        if self.av_for != self.playing_id {
            self.av_for = self.playing_id.clone();
            self.av_manual = false;
        }
        if !self.av_manual {
            self.audio_only = self.audio_auto();
        }
        if self.audio_only && !self.reel {
            self.draw_audio_only(gl);
        }
        // Shorts : panneaux, menu Plus et menu de gauche dessinés par le lecteur de Shorts lui-même
        if self.reel {
            return self.draw_reel(gl);
        }
        let vp = self.vid_p();
        if self.panel != 0 || vp > 0.001 || self.vid_cover() > 0.001 {
            self.draw_panel(gl, vp);
            if self.panel == 0 {
                self.draw_sheet(gl);
                self.draw_geek(gl);
            }
            self.draw_toast(gl, 980.0);
            self.draw_confirm(gl);
            gl.present([0.0; 4]);
            return;
        }
        if self.reel {
            return self.draw_reel(gl);
        }
        if self.confirm.is_some() {
            self.draw_confirm(gl);
            gl.present([0.0; 4]);
            return;
        }
        let meta = match &self.info {
            Some(i) if self.playing_id.as_deref() == Some(i.id.as_str()) => format!("{} • {} • {}", i.ch_name, yt::views(i.views), age(i.ts)),
            _ => self.playing.as_ref().map(|p| p.meta.clone()).unwrap_or_default(),
        };
        // SponsorBlock : vidéo entièrement sponsorisée / en accès exclusif
        let meta = match self.sb_now() {
            Some(c) => format!("{meta} • {} (SponsorBlock)", yt::sb_full_label(&c)),
            None => meta,
        };
        let Some(p) = &self.playing else { return };
        // vidéo pas au format de l'écran (verticale, 4:3…) : bandes noires autour du plan vidéo
        if !self.reel && self.vid_p() <= 0.0 {
            let (x, y, w, h) = self.play_rect();
            if w < 1919.0 || h < 1079.0 {
                const K: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
                gl.rect(0.0, 0.0, x, 1080.0, K);
                gl.rect(x + w, 0.0, 1920.0 - x - w, 1080.0, K);
                gl.rect(x, 0.0, w, y, K);
                gl.rect(x, y + h, w, 1080.0 - y - h, K);
            }
        }
        let a = self.aov.v;
        // horloge permanente : sur la vidéo quand les commandes sont masquées (fondu avec celle des commandes)
        if matches!(self.pref("clock"), "3" | "4") && a < 1.0 && !self.reel {
            let ga = gl.alpha;
            gl.alpha = 1.0 - a;
            self.draw_clock(gl, 1824.0, 138.0, true);
            gl.alpha = ga;
        }
        // commandes masquées : la pastille SponsorBlock reste 10 s en haut à gauche au début de la vidéo
        if a < 1.0 && Instant::now() < self.sbf_until && !self.reel {
            if let Some(c) = self.sb_now() {
                let ga = gl.alpha;
                gl.alpha = 1.0 - a;
                self.draw_sb_pill(gl, &c, 96.0, 70.0, 1.15);
                gl.alpha = ga;
            }
        }
        if a <= 0.0 {
            self.draw_chat(gl);
            self.draw_cc(gl, false);
            self.draw_sheet(gl);
            self.draw_endscreen(gl);
            self.draw_upnext(gl);
            self.draw_geek(gl);
            self.draw_sb_prompt(gl);
            self.draw_toast(gl, 900.0);
            gl.present([0.0; 4]);
            return;
        }
        gl.alpha = a;
        let (w, h) = (gl.w, gl.h);
        gl.grad(0.0, 0.0, w, 330.0, [0.0, 0.0, 0.0, 0.8], [0.0, 0.0, 0.0, 0.0]);
        // bas assombri plus tôt et plus fort (comme l'appli TV) : 0 → 55 % de 440 à 760, puis jusqu'à 92 %
        gl.grad(0.0, 440.0, w, 320.0, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.55]);
        gl.grad(0.0, 760.0, w, h - 760.0, [0.0, 0.0, 0.0, 0.55], [0.0, 0.0, 0.0, 0.92]);
        // titre en gras 40 px (ligne de base 138), méta 23 px juste dessous, comme l'appli TV
        let tg = self.asg.v;
        if tg > 0.0 {
            gl.rect(0.0, 0.0, w, h, [0.0, 0.0, 0.0, 0.55 * tg]);
        }
        let scrubbing = self.seek_wait && self.seek.is_some() && self.scrub_min;
        let sbcat = self.sb_now();
        if !scrubbing {
            // vidéo entièrement sponsorisée / en accès exclusif : pastille SponsorBlock à gauche du titre
            let tx = match &sbcat {
                Some(c) => 96.0 + self.draw_sb_pill(gl, c, 96.0, 100.0, 1.15) + 18.0,
                None => 96.0,
            };
            let lines = gl.text_wrap(&p.title, tx, 138.0, 50.0, 40, 2, [0.95, 0.95, 0.95, 1.0], 1396.0 - tx, 2).max(1);
            gl.text(&meta, 96.0, 138.0 + (lines - 1) as f32 * 50.0 + 51.0, 23, 0, [0.93, 0.93, 0.93, 1.0], 1300.0);
        }
        if matches!(self.pref("clock"), "2" | "3" | "4") && (!scrubbing || matches!(self.pref("clock"), "3" | "4")) {
            self.draw_clock(gl, 1824.0, 138.0, false);
        }
        gl.alpha = a * (1.0 - tg);
        let fbar = self.ov_focus == 0;
        if p.live && p.dvr > 0 {
            // direct avec retour en arrière : barre de la fenêtre DVR, badge rouge au direct, gris en retard
            let (lag, at_live) = self.live_lag();
            let edge = crate::live_edge_ms().unwrap_or(0);
            let lo = (edge - p.dvr).max(0);
            const TC: [f32; 4] = [0.72, 0.72, 0.72, 1.0];
            let bw = gl.measure("EN DIRECT", 22, 1) + 24.0;
            gl.rrect(96.0, 654.0, bw, 36.0, 6.0, if at_live { RED } else { [1.0, 1.0, 1.0, 0.22] });
            gl.text("EN DIRECT", 108.0, 680.0, 22, 1, WHITE, bw);
            if !at_live {
                gl.text(&format!("-{}", hms(lag)), 96.0 + bw + 18.0, 680.0, 22, 1, TC, 300.0);
            }
            let f = if at_live { 1.0 } else { (1.0 - lag as f32 / (edge - lo).max(1) as f32).clamp(0.0, 1.0) };
            gl.rrect(96.0, 710.0, 1728.0, 8.0, 4.0, [1.0, 1.0, 1.0, 0.35]);
            let lw = (1728.0 * f).max(8.0);
            let gb = if self.bar_full() { [96.0, 710.0, 1728.0, 8.0] } else { [96.0, 710.0, lw, 8.0] };
            gl.paint_rrect(96.0, 710.0, lw, 8.0, 4.0, 0.0, &self.bar_paint(fbar), gb);
            if fbar {
                gl.circle(96.0 + 1728.0 * f, 714.0, 12.0, WHITE);
            }
        } else if p.live {
            let bw = gl.measure("EN DIRECT", 24, 1) + 28.0;
            gl.rrect(96.0, 668.0, bw, 40.0, 8.0, RED);
            gl.text("EN DIRECT", 110.0, 697.0, 24, 1, WHITE, bw);
        } else {
            let pos = if self.aseek_on {
                self.aseek_v() as i64
            } else {
                let real = self.seek.map(|s| s.0).or_else(|| self.shown_pos()).unwrap_or(0);
                match self.aret.filter(|r| r.1.elapsed() < Duration::from_millis(160)) {
                    Some((from, t0)) => {
                        let u = (t0.elapsed().as_secs_f32() / 0.15).min(1.0);
                        (from + (real as f32 - from) * (1.0 - (1.0 - u).powi(3))) as i64
                    }
                    None => real,
                }
            };
            let target = self.seek.map_or(pos, |s| s.0);
            let f = (pos as f32 / p.dur.max(1) as f32).clamp(0.0, 1.0);
            // temps et chapitre (« 0:11 • The goal of the video ») en gris clair, durée plus sombre, comme l'appli TV
            const TC: [f32; 4] = [0.82, 0.82, 0.82, 1.0];
            const DC: [f32; 4] = [0.667, 0.667, 0.667, 1.0];
            // avance rapide aux flèches : seulement la barre et l'aperçu (comme l'appli YouTube)
            let scrub = self.seek_wait && self.seek.is_some() && self.scrub_min;
            if !scrub {
                let lbl = match self.chapters.iter().rev().find(|c| c.0 <= pos) {
                    Some((_, ct)) => format!("{} • {ct}", hms(pos)),
                    None => hms(pos),
                };
                gl.text(&lbl, 96.0, 685.0, 22, 1, TC, 1400.0);
                // à droite : durée totale, temps restant ou les deux (réglage), et durée sans les passages
                // SponsorBlock affichés sur la barre, entre parenthèses
                let left = (p.dur - pos).max(0);
                let mut d = match self.pref("time_r") {
                    "left" => format!("-{}", hms(left)),
                    "both" => format!("-{} / {}", hms(left), hms(p.dur)),
                    _ => hms(p.dur),
                };
                if self.pref("time_sb") == "1" {
                    let mut seg: Vec<(i64, i64)> = self.skips.iter().filter(|g| g.2 != "poi_highlight" && self.skip_on(&g.2) && g.1 > g.0).map(|g| (g.0.max(0), g.1.min(p.dur))).collect();
                    seg.sort();
                    let (mut cut, mut end) = (0i64, i64::MIN);
                    for (a, b) in seg {
                        let a = a.max(end);
                        if b > a {
                            cut += b - a;
                        }
                        end = end.max(b);
                    }
                    if cut > 0 {
                        d = format!("{d} ({} sans passages)", hms(p.dur - cut));
                    }
                }
                let dw = gl.measure(&d, 22, 1);
                gl.text(&d, 1824.0 - dw, 685.0, 22, 1, DC, 700.0);
            }
            // barre de 8 px coupée aux chapitres (6 px de vide juste avant chaque chapitre, comme YouTube) ;
            // sélectionnée (avance rapide) : partie lue en couleur + curseur blanc
            let fx = 96.0 + 1728.0 * f;
            let dur_f = p.dur.max(1) as f32;
            let xof = |ms: i64| 96.0 + 1728.0 * (ms as f32 / dur_f).clamp(0.0, 1.0);
            // épaisseur de chaque morceau (8 à 12 px, centré sur 714) ; coins arrondis recalculés sur l'épaisseur
            // (demi-hauteur : plus arrondi que YouTube, choix de l'utilisateur)
            let rr = |w: f32, h: f32| (h / 2.0).min(w / 2.0);
            let navc = self.chap_nav.and_then(|i| self.chapters.get(i).map(|c| (xof(c.0), self.chapters.get(i + 1).map_or(1830.0, |n| xof(n.0)))));
            // passages SponsorBlock : morceaux de barre à part, de leur couleur, comme des chapitres
            let sbs: Vec<(f32, f32, crate::gl::Rgba)> = self.skips.iter().filter(|g| self.skip_on(&g.2) && g.1 > g.0).map(|g| (xof(g.0), xof(g.1), self.sb_cfg(&g.2).2)).collect();
            let mut cuts: Vec<f32> = self.chapters.iter().skip(1).map(|c| xof(c.0)).collect();
            for (a, b, _) in &sbs {
                if *a > 104.0 {
                    cuts.push(*a);
                }
                cuts.push(b + 6.0);
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() < 8.0);
            cuts.retain(|c| *c > 104.0 && *c < 1824.0);
            cuts.push(1830.0);
            // « les plus regardés » pendant l'avance rapide (comme YouTube) : courbe blanche à 20 % posée sur la
            // barre, de 6 à 60 px, coupée aux chapitres
            if self.seek_wait && self.seek.is_some() && self.scrub_min && self.heat.len() >= 2 {
                let n = self.heat.len();
                let mut x = 96.0f32;
                while x < 1824.0 {
                    let in_gap = cuts.iter().any(|c| x + 3.0 > c - 6.0 && x < *c);
                    if !in_gap {
                        let f = ((x + 1.5 - 96.0) / 1728.0 * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
                        let i = (f.floor() as usize).min(n - 2);
                        let u = f - i as f32;
                        let u = u * u * (3.0 - 2.0 * u);
                        let v = self.heat[i] + (self.heat[i + 1] - self.heat[i]) * u;
                        let h = 6.0 + 54.0 * v.clamp(0.0, 1.0);
                        gl.rect(x, 710.0 - h, 3.0f32.min(1824.0 - x), h, [1.0, 1.0, 1.0, 0.2]);
                    }
                    x += 3.0;
                }
            }
            let mut x0 = 96.0f32;
            // partie lue : couleur unie ou dégradé, étalé sur toute la barre (la lecture le dévoile) ou sur la
            // seule partie lue
            let bp = self.bar_paint(fbar);
            let full = self.bar_full();
            for (i, c) in cuts.iter().enumerate() {
                let last = i + 1 == cuts.len();
                let x1 = if last { 1824.0 } else { c - 6.0 };
                if x1 > x0 {
                    let mid = (x0 + x1) / 2.0;
                    let cur = fx >= x0 - 3.0 && fx <= x1 + 3.0;
                    let bh = 8.0 + 4.0 * if cur { self.acur.v } else { self.abar.v };
                    let by = 714.0 - bh / 2.0;
                    if let Some((_, _, col)) = sbs.iter().find(|s| mid >= s.0 && mid <= s.1) {
                        gl.rrect(x0, by, x1 - x0, bh, rr(x1 - x0, bh), *col);
                    } else if navc.is_some_and(|(a, b)| mid >= a && mid < b) {
                        // chapitre sélectionné dans la rangée des chapitres : morceau blanc
                        gl.rrect(x0, by, x1 - x0, bh, rr(x1 - x0, bh), WHITE);
                    } else {
                        gl.rrect(x0, by, x1 - x0, bh, rr(x1 - x0, bh), [1.0, 1.0, 1.0, 0.35]);
                        if fx > x0 {
                            let w = (fx.min(x1) - x0).max(6.0);
                            let gb = if full { [96.0, by, 1728.0, bh] } else { [96.0, by, (fx - 96.0).max(6.0), bh] };
                            gl.paint_rrect(x0, by, w, bh, rr(w, bh), 0.0, &bp, gb);
                        }
                    }
                }
                x0 = *c;
            }
            // moment fort (SponsorBlock) : losange blanc sur la barre ; barre sélectionnée : « ▲ Moment fort »
            let (poi_on, _, poi_col) = self.sb_cfg("poi_highlight");
            if poi_on {
                if let Some(h) = self.skips.iter().find(|g| g.2 == "poi_highlight").map(|g| g.0) {
                    let x = 96.0 + 1728.0 * (h as f32 / p.dur.max(1) as f32).clamp(0.0, 1.0);
                    // couleur choisie dans les réglages (SponsorBlock → Passages)
                    gl.rect(x - 5.0, 709.0, 10.0, 10.0, poi_col);
                    if fbar {
                        // croix directionnelle (Haut) puis « Moment fort »
                        let t = "Moment fort";
                        let w = gl.measure(t, 20, 1) + 34.0;
                        let tx = (x - w / 2.0).clamp(96.0, 1824.0 - w);
                        if dpad != 0 {
                            gl.image_rgba(dpad, tx, 698.0 - 54.0, 28.0, 28.0, 1.0);
                        }
                        gl.text(t, tx + 34.0, 698.0 - 33.0, 20, 1, poi_col, 400.0);
                    }
                }
            }
            if fbar && self.chap_nav.is_none() {
                gl.circle(96.0 + 1728.0 * f, 714.0, 14.5, WHITE);
            }
            // aperçu et rangée des chapitres : avance rapide commandes masquées seulement (comme YouTube)
            if self.seek.is_some() && (self.scrub_min || !self.seek_wait) {
                let dur = p.dur;
                if self.strip_shown() {
                    self.draw_chap_strip(gl, target, pos, dur);
                } else {
                    self.draw_seek_preview(gl, target, pos, dur);
                }
            }
        }
        // boutons : chaîne, description, abonnement, précédente / lecture / suivante, j'aime, je n'aime pas, commentaires
        if !scrubbing {
            self.draw_buttons(gl);
            gl.alpha = a;
            self.draw_sugg(gl);
        }
        gl.alpha = 1.0;
        if self.sg.is_none() && self.seek.is_none() {
            self.draw_cc(gl, true);
        }
        self.draw_sheet(gl);
        self.draw_menu(gl);
        self.draw_endscreen(gl);
        self.draw_upnext(gl);
        self.draw_geek(gl);
        self.draw_toast(gl, 900.0);
        gl.present([0.0; 4]);
    }

    fn draw(&mut self, gl: &mut Gl) {
        gl.ox = 0.0;
        gl.alpha = 1.0;
        // entrée d'une page : fondu et glissement depuis la droite (le menu de gauche reste fixe)
        let t = (self.page_at.elapsed().as_secs_f32() / 0.26).min(1.0);
        if t < 1.0 && self.playing.is_none() {
            let k = 1.0 - (1.0 - t).powi(3);
            gl.alpha = 0.15 + 0.85 * k;
            gl.ox = 40.0 * (1.0 - k);
        }
        *self.foc_card.borrow_mut() = None;
        if self.saver.is_some() {
            return self.draw_saver(gl);
        }
        let tw = match self.pref("thumb_q") {
            "light" => 480,
            "normal" => 640,
            "sharp" => 960,
            // Auto : nette si le débit le permet (> 1,5 Mo/s), légère s'il est faible (< 300 Ko/s) ; ne change
            // qu'avec un écart net (pas d'aller-retour)
            _ => {
                let k = THUMB_KBS.load(std::sync::atomic::Ordering::Relaxed);
                let cur = THUMB_W.load(std::sync::atomic::Ordering::Relaxed);
                match k {
                    0 => cur,
                    k if k > 1500 => 960,
                    k if k < 300 => 480,
                    k if (600..1200).contains(&k) => 640,
                    _ => cur,
                }
            }
        };
        if THUMB_W.swap(tw, std::sync::atomic::Ordering::Relaxed) != tw {
            // qualité changée : miniatures redemandées
            self.flush_tex = true;
        }
        gl.accent = match self.pref("accent") {
            "red" => [1.0, 0.0, 0.2, 1.0],
            "blue" => [0.24, 0.6, 1.0, 1.0],
            "green" => [0.2, 0.85, 0.4, 1.0],
            "purple" => [0.65, 0.4, 1.0, 1.0],
            "orange" => [1.0, 0.6, 0.0, 1.0],
            "yellow" => [1.0, 0.85, 0.2, 1.0],
            _ => FOC,
        };
        // cadre des cartes : couleur unie, dégradé ou une couleur par côté (anciens réglages repris)
        gl.frame = self.paint("frame");
        if let crate::paint::Paint::Solid(c) = gl.frame {
            gl.accent = c;
        }
        if self.sed.as_ref().is_some_and(|e| e.onb) {
            return self.draw_onb(gl);
        }
        if self.pin.is_some() {
            return self.draw_pin(gl);
        }
        if self.picker.as_ref().is_some_and(|p| p.2) {
            return self.draw_picker(gl);
        }
        if self.picker.is_some() || (self.rail && self.rail_acct && self.playing.is_none()) {
            return self.draw_picker_panel(gl);
        }
        // Short en cours de chargement : le lecteur de Shorts reste affiché (cadre noir + roue)
        // (liste encore en chargement : le lecteur s'affiche tout de suite, roue dans le cadre, squelette à droite)
        if self.reel {
            return self.draw_reel(gl);
        }
        if self.playing.is_none() && self.replay.is_some() {
            gl.present(BLACK);
            return;
        }
        if self.playing.is_some() {
            return self.draw_overlay(gl);
        }
        if self.tab == 2 {
            return self.draw_channel(gl);
        }
        if self.tab == 3 {
            return self.draw_search(gl);
        }
        // écran de liaison de la session web (Paramètres, ou étape 2 juste après l'ajout du compte)
        if self.link_scr {
            return self.draw_link_scr(gl);
        }
        if self.rows().is_empty() && self.tab != 2 && self.login.is_some() {
            return self.draw_login(gl);
        }

        self.draw_browse(gl);
    }
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

fn new_st(c: Cfg) -> St {
    let now = Instant::now();
    crate::cast::set_cfg(&c.srv, &c.dev, &c.dev0);
    St {
        c: c.clone(),
        login: None,
        toast: None,
        home: vec![],
        subs: vec![],
        home_err: None,
        tab: 0,
        rail: false,
        ri: 1,
        r: 0,
        cols: vec![],
        ay: Anim::default(),
        ax: vec![],
        arail: Anim::default(),
        arsel: Anim::default(),
        arscr: Anim::default(),
        from_reel: false,
        aov: Anim::default(),
        tex: HashMap::new(),
        want: HashSet::new(),
        thumb_retry: HashMap::new(),
        res: HashMap::new(),
        asked: HashSet::new(),
        focus_at: now,
        playing: None,
        paused: false,
        kept: false,
        recov: None,
        decfails: None,
        hires_off: None,
        ov_until: now,
        ov_hide: false,
        ov_focus: yt::PLAY,
        seek: None,
        hold: None,
        chapters: vec![],
        clock_min: 99,
        seek_last: None,
        seek_wait: false,
        seek_pause: false,
        seek_snap: false,
        aseek_from: 0.0,
        aseek_to: 0.0,
        aseek_t0: Instant::now(),
        aseek_on: false,
        abar: Anim::default(),
        acur: Anim::default(),
        chap_nav: None,
        strip_from: 0.0,
        strip_to: 0.0,
        strip_t0: Instant::now(),
        strip_seen: Instant::now(),
        aret: None,
        scrub_min: false,
        strip_at: None,
        chap_th: vec![],
        heat: vec![],
        seek_grid: None,
        back_at: None,
        start_pending: true,
        sec: (0, 0, false),
        flush_tex: false,
        pv: None,
        fstep: None,
        fstep_at: None,
        audio_only: false,
        last_input: Instant::now(),
        saver: None,
        saver_keep: None,
        av_manual: false,
        av_for: None,
        foc_card: std::cell::RefCell::new(None),
        deco_tex: Default::default(),
        deco_at: Default::default(),
        cast_active: false,
        seek_hold: None,
        cast_wait: None,
        cast_at: None,
        cast_sig: (String::new(), -9),
        cast_up: String::new(),
        gbtn: Glide::default(),
        gsheet: Glide::default(),
        gsscr: Glide::default(),
        gsrch: Glide::default(),
        gsrad: Glide::default(),
        gsetp: Glide::default(),
        gsets: Glide::default(),
        gmenu: Glide::default(),
        gmscr: Glide::default(),
        gpan: Glide::default(),
        gend: Glide::default(),
        gpick: Glide::default(),
        gpkr: Glide::default(),
        gconf: Glide::default(),
        gprad: Glide::default(),
        gchan: Glide::default(),
        gtop: Glide::default(),
        gsbtn: Glide::default(),
        gsbtnr: Glide::default(),
        gsubl: Glide::default(),
        gtopr: Glide::default(),
        ged: Glide::default(),
        gedr: Glide::default(),
        gpop: Glide::default(),
        gpopr: Glide::default(),
        chk: Default::default(),
        chk_at: Default::default(),
        def_on: default_profile(&c).is_some(),
        ha_sig: (String::new(), -1),
        cast_sent: now,
        cast_code: None,
        // ancienne copie des cookies (avant le 21 nov.) : la session est maintenant gardée par le serveur
        web_cookie: {
            let _ = std::fs::remove_file(format!("{}/cookies.txt", c.files));
            std::fs::read_to_string(format!("{}/webname.txt", c.files)).ok().filter(|s| !s.is_empty()).map(|_| String::new())
        },
        web_name: std::fs::read_to_string(format!("{}/webname.txt", c.files)).ok().filter(|s| !s.is_empty()),
        web_link: None,
        link_scr: false,
        web_qr: None,
        link_step: false,
        login_qr: None,
        web_poll: Instant::now(),
        web_bad: false,
        web_checked: None,
        sleep_at: None,
        rail_acct: false,
        rail_hover: None,
        empty_since: None,
        acct_anim: None,
        pcache: HashMap::new(),
        tex_q: Default::default(),
        reval: HashSet::new(),
        prefetch: HashSet::new(),
        prefetch_at: None,
        hbar: 0,
        hsearch: false,
        sscope: "",
        search_back: None,
        sleep_end: false,
        looping: None,
        upnext: None,
        up_skip: None,
        dpad: None,
        mlogo: None,
        logo_s: std::cell::Cell::new(0),
        logo_g: std::cell::Cell::new(0),
        pair_sig: String::new(),
        logo_f: std::cell::Cell::new(0),
        es: vec![],
        es_foc: yt::ES_CARD,
        ended: false,
        es_nav: false,
        es_shown: false,
        es_paused: false,
        geek: false,
        geek_t: Instant::now(),
        sheet_back: None,
        q_force: None,
        geek_hist: std::collections::VecDeque::new(),
        geek_dl: 0,
        geek_n: 0,
        geek_cpn: String::new(),
        hist_id: None,
        hist_at: now,
        hist_n: 0,
        hist_seg: None,
        hist_final: false,
        hist_paused: false,
        pending_play: None,
        drawn_once: false,
        prepared: None,
        info: None,
        playing_id: None,
        avatars: HashMap::new(),
        av_meta: HashMap::new(),
        av_bytes: 0,
        avatar_asked: HashSet::new(),
        panel: 0,
        pscroll: 0,
        desc_wrap: vec![],
        pfocus: 0,
        pstack: vec![],
        apan: Anim { v: 0.0, to: 0.0 },
        vb: (0.0, 0.0, Instant::now()),
        vbr: None,
        cwrap: vec![],
        sugg: vec![],
        sugg_for: None,
        sugg_auto: None,
        sg: None,
        asg: Anim { v: 0.0, to: 0.0 },
        agr: Anim { v: 0.0, to: 0.0 },
        phist: vec![],
        hb: 0,
        ahdr: Anim { v: 1.0, to: 1.0 },
        spage: None,
        srows: vec![],
        sli: 0,
        ssel: 0,
        sin: true,
        sub_q: String::new(),
        sub_full: None,
        sub_bar: false,
        set_bar: false,
        sub_back: false,
        sub_hdr: false,
        sub_mic: false,
        set_mic: false,
        asl: Anim { v: 0.0, to: 0.0 },
        shead: HashMap::new(),
        stabs: HashMap::new(),
        spend: false,
        alist: Anim { v: 0.0, to: 0.0 },
        sq: String::new(),
        ssug: vec![],
        shist: vec![],
        sres: vec![],
        sfoc: 1,
        sfrom: 1,
        skey: 0,
        skm: 0,
        sli2: 0,
        sask: false,
        sauto: false,
        smore: String::new(),
        sbusy: false,
        squiet: String::new(),
        hshist: vec![],
        lstack: vec![],
        reel: false,
        rlist: vec![],
        rbadges: HashMap::new(),
        hmore: HashMap::new(),
        page_seen: String::new(),
        page_at: Instant::now(),
        seti_seen: 0,
        lback: false,
        hpaused: false,
        hist_act: None,
        subs_none: false,
        home_nudge: None,
        hfdrop: None,
        plbtn: 0,
        pl_loop: false,
        seti_prev: None,
        seti_dir: 0.0,
        aseth: Anim::default(),
        aseth_k: usize::MAX,
        seti_at: Instant::now(),
        hmore_busy: HashSet::new(),
        ridx: 0,
        rcont: None,
        rfoc: 0,
        rfoc_at: Instant::now(),
        rsub: None,
        chan_reel: false,
        rnotif: None,
        rnotif_asked: String::new(),
        rdrop: None,
        rloop: false,
        reel_keep: false,
        rload_at: Instant::now(),
        rready_seen: false,
        chan_about: false,
        chan_tab_ret: None,
        lchip: None,
        sb_prompt: None,
        sb_muted: false,
        hidden: HashMap::new(),
        sbp: (0, 0, 0, 0),
        look: Default::default(),
        sbvp: (0, 0),
        adm: Default::default(),
        syncing: false,
        blk: (0, None),
        vfor: 0,
        cm_vote: HashMap::new(),
        confirm_text: None,
        copen: 0,
        cowrap: vec![],
        creplies_for: String::new(),
        creplies: vec![],
        crwrap: vec![],
        spls_for: String::new(),
        spls: vec![],
        spls_th: vec![],
        a_force: None,
        reasons: vec![],
        creport: None,
        reason_i: 0,
        tcol: HashMap::new(),
        stopped_at: Instant::now(),
        replay: None,
        wait_gen: None,
        pos: HashMap::new(),
        pos_loaded: false,
        pos_at: Instant::now(),
        pos_written: Instant::now(),
        prefs: yt::load_prefs(&c.files),
        set_i: 1,
        set_c: 0,
        set_lv: false,
        set_o: 0,
        set_in: false,
        set_confirm: false,
        aset: Anim { v: 0.0, to: 0.0 },
        cc_tracks: vec![],
        cc_for: None,
        cc_sel: None,
        cues: vec![],
        cue_last: (0, 0),
        sheet: 0,
        sheet_i: 0,
        speed: 1.0,
        ch_speed: None,
        cur_ch: String::new(),
        menu: None,
        sb: None,
        queue: vec![],
        qpos: 0,
        update: None,
        changelog: None,
        upd_sel: 0,
        upd_scroll: false,
        upd_line: 0,
        upd_busy: false,
        picker: None,
        pk_row: 0,
        ime_sel: None,
        ime_open: false,
        pinfo: HashMap::new(),
        acct_panel: None,
        pin: None,
        sed: None,
        unlocked: false,
        vlisten: false,
        skips: vec![],
        skips_for: None,
        sb_full: None,
        chat_for: None,
        sbf: HashMap::new(),
        sbf_asked: HashSet::new(),
        sbf_until: Instant::now(),
        chat: Default::default(),
        chat_show: false,
        open_req: None,
        skipped: HashSet::new(),
        vtext: String::new(),
        vlvl: Anim { v: 0.0, to: 0.0 },
        comments: vec![],
        cnext: None,
        cload: false,
        comments_for: None,
        chan: None,
        chan_rows: vec![],
        prev: None,
        chan_stack: vec![],
        hdr: false,
        chan_for_video: None,
        chan_ret: None,
        me: None,
        confirm: None,
    }
}

/// Budget mémoire des grandes images (pochettes, bannières, économiseur…) selon la RAM de la TV : 1/20 de la
/// RAM, entre 48 et 160 Mo (1,8 Go -> ~90 Mo ; 2,4 Go -> ~120 Mo). Lu une fois.
fn img_budget() -> usize {
    static B: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *B.get_or_init(|| {
        let kb: usize = std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| s.lines().find(|l| l.starts_with("MemTotal:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok())).unwrap_or(2 << 20);
        let b = (kb * 1024 / 20).clamp(48 << 20, 160 << 20);
        crate::l!("budget des images : {} Mo (RAM {} Mo)", b >> 20, kb >> 10);
        b
    })
}

thread_local! {
    /// mesure des trames : (nombre, préparation µs, pire préparation, envoi µs, miniatures µs, début)
    static PERF: std::cell::RefCell<(u64, u64, u64, u64, u64, Instant)> = std::cell::RefCell::new((0, 0, 0, 0, 0, Instant::now()));
}

fn run(c: Cfg, rx: Receiver<Ev>) {
    let (ttx, trx) = channel::<String>();
    let trx = Arc::new(Mutex::new(trx));
    for i in 0..6 {
        let (s, r) = (c.srv.clone(), trx.clone());
        thread::Builder::new().name(format!("thumb{i}")).spawn(move || thumbs(s, r)).unwrap();
    }
    let mut st = new_st(c.clone());
    // premier lancement : choix du serveur (puis « Qui regarde ? ») ; plusieurs comptes, ou compte verrouillé :
    // « Qui regarde ? » au démarrage
    if c.onb {
        st.sed = Some(yt::SrvEd::new(SRV_DEFAULT, true));
    } else if default_profile(&c).is_none() && (profiles(&c).len() > 1 || prof_locked(&c, &c.dev)) {
        st.open_picker(true);
    }
    let mut auto = c.auto.clone();
    let mut gl: Option<Gl> = None;
    let mut win = 0usize;
    let mut win_seen = false;
    let mut dirty = true;
    let mut animating = false;
    let mut warming = false;
    let mut last = Instant::now();
    loop {
        // réveils : animation en cours (on enchaîne les trames, cadencées par la synchro verticale),
        // commandes du lecteur affichées (le temps défile), préchargement au focus (300 ms)
        let wait = if animating {
            Duration::ZERO
        } else if !st.tex_q.is_empty() || warming {
            // miniatures à envoyer, caractères à préparer : on revient vite, sans tourner à vide
            Duration::from_millis(6)
        } else if st.playing.is_some() {
            if !st.cues.is_empty() || !st.skips.is_empty() {
                Duration::from_millis(100)
            } else if st.ov_visible() || st.toast.is_some() {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(1)
            }
        } else if st.empty_since.is_some() || st.rail_hover.is_some() {
            // squelette (pulsation) ou survol du menu en attente
            Duration::from_millis(33)
        } else if st.rows().is_empty() {
            Duration::from_secs(1)
        } else {
            Duration::from_millis(300).saturating_sub(st.focus_at.elapsed()).max(Duration::from_millis(20)).min(Duration::from_secs(1))
        };
        // accès au serveur retiré (TV révoquée dans le panneau) : arrêt de la lecture, écran d'accueil
        if net::REVOKED.load(Relaxed) && !st.sed.as_ref().is_some_and(|e| e.onb) {
            crate::l!("accès au serveur retiré : retour à l'écran d'accueil");
            if st.playing.is_some() {
                st.stop_playing();
            }
            st.saver = None;
            let mut e = yt::SrvEd::new(&st.srv_text(), true);
            e.st = 3;
            e.msg = "Accès retiré par l'administrateur du serveur.".into();
            st.sed = Some(e);
            st.c.onb = true;
            dirty = true;
        }
        let first = match rx.recv_timeout(wait) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if first.is_none() && st.empty_since.is_some_and(|t| t.elapsed() > Duration::from_millis(300)) {
            dirty = true;
        }
        if first.is_none() && st.playing.is_some() && (st.ov_visible() || st.aov.v > 0.0) {
            dirty = true;
        }
        for ev in first.into_iter().chain(std::iter::from_fn(|| rx.try_recv().ok())) {
            match ev {
                Ev::Surf(w, ww, hh) => {
                    if let Some(g) = gl.as_mut() {
                        unsafe { crate::ffi::ANativeWindow_release(w as _) };
                        g.resize(ww, hh);
                    } else {
                        gl = Gl::new(w, ww, hh);
                        // retour dans l'appli : accueil et abonnements redemandés (progression regardée ailleurs)
                        if win_seen && st.picker.is_none() {
                            let bg = BOOT_GEN.fetch_add(1, Relaxed) + 1;
                            spawn_boot(st.c.clone(), bg);
                        }
                        win_seen = true;
                        win = w;
                        crate::l!("interface {ww}x{hh} prête ({} ms)", ms());
                    }
                    dirty = true;
                }
                Ev::Gone(ack) => {
                    if let Some(mut g) = gl.take() {
                        g.destroy();
                    }
                    if win != 0 {
                        unsafe { crate::ffi::ANativeWindow_release(win as _) };
                        win = 0;
                    }
                    st.tex.clear();
                    st.want.clear();
                    // les textures meurent avec le contexte : avatars et bannières seront redemandés
                    st.avatars.clear();
                    st.av_meta.clear();
                    st.av_bytes = 0;
                    st.dpad = None;
                    st.mlogo = None;
                    st.logo_s.set(0);
                    st.logo_g.set(0);
                    st.logo_f.set(0);
                    st.deco_tex.set((0, 0));
                    st.avatar_asked.clear();
                    let _ = ack.send(());
                }
                Ev::Key(k) => dirty |= st.key(k),
                Ev::LongOk => {
                    // appui long sur une carte vidéo : menu d'options (comme l'appli TV)
                    // pas dans les Paramètres (onglet 5), la page de mise à jour (6) ni l'écran de liaison :
                    // leurs rangées cachées garderaient une carte vidéo « en focus »
                    if st.playing.is_none() && !st.rail && st.menu.is_none() && !(st.tab == 1 && st.sin) && !matches!(st.tab, 5 | 6) && !st.link_scr && st.confirm.is_none() {
                        // la carte doit être celle qui est vraiment sélectionnée à l'écran (dans tous les écrans :
                        // recherche, chaîne, Bibliothèque…) : pas quand la sélection est sur un bouton, le clavier…
                        let drawn = st.foc_card.borrow().as_ref().map(|f| f.0.clone());
                        if let Some(it) = drawn.filter(|d| d.len() == 11).and_then(|d| st.rows().iter().flat_map(|r| r.items.iter()).find(|x| x.id == d).cloned()) {
                            let short = it.short || it.badges.contains("REEL");
                            st.open_menu(&it.id, &it.title, &it.ch, short);
                            dirty = true;
                        }
                    }
                }
                Ev::Menu(id, items) => {
                    if let Some(m) = st.menu.as_mut().filter(|m| m.id == id) {
                        // « H » : ligne « Chaîne • @identifiant » de l'en-tête
                        if let Some(h) = items.iter().find(|x| x.1 == "H") {
                            m.sub = h.2.clone();
                        }
                        let mut items: Vec<_> = items.into_iter().filter(|x| x.1 != "H").collect();
                        if !m.ch.is_empty() {
                            items.push((usize::MAX, "blk".into(), format!("Bloquer la chaîne « {} »", m.ch), m.ch.clone()));
                        }
                        m.items = items;
                        m.loading = false;
                        dirty = true;
                    }
                }
                Ev::Reasons(v) => {
                    st.reasons = v;
                    dirty = true;
                }
                Ev::Notif(id, cur, opts) => {
                    st.rnotif = Some((id, cur, opts));
                    dirty = true;
                }
                Ev::Pls(id, pls, ths) => {
                    // « Enregistrer la vidéo » (panneau du lecteur) : liste et vignettes
                    if st.sheet == 12 && st.spls_for == id {
                        for u in &ths {
                            st.want_pl_thumb(u);
                        }
                        st.spls = pls.clone();
                        st.spls_th = ths;
                        dirty = true;
                    }
                    if let Some(m) = st.menu.as_mut().filter(|m| m.id == id) {
                        m.pls = pls;
                        m.mode = 1;
                        m.sel = 0;
                        m.loading = false;
                        dirty = true;
                    }
                }
                Ev::Endscreen(id, v) => {
                    if st.playing_id.as_deref() == Some(id.as_str()) {
                        st.es = v;
                        dirty = true;
                    }
                }
                Ev::SbFull(v) => {
                    let any = v.iter().any(|x| x.1.is_some());
                    if st.sbf.len() > 5000 {
                        st.sbf.clear();
                        st.sbf_asked.clear();
                    }
                    st.sbf.extend(v);
                    // vidéos entières masquées : elles quittent les listes déjà affichées (selon la rubrique)
                    if any {
                        st.sbv_apply();
                    }
                    dirty = true;
                }
                Ev::Open(id) => {
                    st.open_req = Some(id);
                    dirty = true;
                }
                Ev::NewVids(dev, v) => {
                    if dev == st.c.dev {
                        for (id, t) in &v {
                            crate::jv::notif(id, "Nouvelle vidéo", t);
                        }
                        // appli ouverte, pas en lecture : aussi une bulle
                        if st.playing.is_none() {
                            if let Some((_, t)) = v.first() {
                                st.toast(t.clone());
                            }
                        }
                    }
                    dirty = true;
                }
                Ev::HomeMore(toks, got) => {
                    match got {
                        None => {
                            st.hmore = toks.into_iter().collect();
                            st.hmore_busy.clear();
                        }
                        Some((title, items)) => {
                            st.hmore_busy.remove(&title);
                            match toks.into_iter().next() {
                                Some((_, c)) => {
                                    st.hmore.insert(title.clone(), c);
                                }
                                None => {
                                    st.hmore.remove(&title);
                                }
                            }
                            // cartes ajoutées au bout de la rangée (filtres de contenu appliqués, sans doublon)
                            let add = st.filt(vec![Row { title: title.clone(), items }], "home");
                            if let Some(r) = st.home.iter_mut().find(|r| r.title == title) {
                                let have: HashSet<String> = r.items.iter().map(|x| x.id.clone()).collect();
                                r.items.extend(add.into_iter().flat_map(|r| r.items).filter(|x| !have.contains(&x.id)));
                            }
                            dirty = true;
                        }
                    }
                }
                Ev::Launcher(s) => {
                    if st.pref("launcher") != "0" {
                        crate::jv::channels(&s);
                    }
                }
                Ev::Chat(id, v) => {
                    if st.chat_for.as_deref() == Some(id.as_str()) {
                        for m in &v {
                            st.want_small(&m.photo);
                        }
                        st.chat.extend(v);
                        while st.chat.len() > 40 {
                            // avatar qui n'est plus affiché : texture libérée (un direct apporte des milliers d'auteurs)
                            let m = st.chat.pop_front().unwrap();
                            if !m.photo.is_empty() && !st.chat.iter().any(|x| x.photo == m.photo) {
                                if let Some((o, _)) = st.av_meta.remove(&m.photo) {
                                    st.av_bytes = st.av_bytes.saturating_sub(o);
                                }
                                if let (Some(t), Some(g)) = (st.avatars.remove(&m.photo), gl.as_mut()) {
                                    g.tex_free(t);
                                }
                                st.avatar_asked.remove(&m.photo);
                            }
                        }
                        dirty = true;
                    }
                }
                Ev::Skip(id, mut v) => {
                    if st.skips_for.as_deref() == Some(id.as_str()) {
                        st.sb_full = v.iter().find_map(|x| x.2.strip_prefix("full:").map(str::to_owned));
                        v.retain(|x| !x.2.starts_with("full:"));
                        st.skips = v;
                        dirty = true;
                    }
                }
                Ev::ImeText(t) if st.blk.1.is_some() => {
                    st.blk.1 = Some(t.chars().take(60).collect());
                    dirty = true;
                }
                Ev::ImeDone(ok) if st.blk.1.is_some() => {
                    st.ime_open = false;
                    let t = st.blk.1.take().unwrap_or_default();
                    if ok {
                        st.block_add(false, &t);
                    }
                    dirty = true;
                }
                Ev::ImeSel(p) => {
                    st.ime_sel = Some(p);
                    dirty = true;
                }
                Ev::ImeText(t) if st.sed.is_some() => {
                    if let Some(e) = st.sed.as_mut() {
                        e.edited(&t);
                    }
                    dirty = true;
                }
                Ev::ImeDone(_) if st.sed.is_some() => {
                    st.ime_open = false;
                    if let Some(e) = st.sed.as_mut() {
                        // fenêtre de demande : vers Envoyer ; adresse : vers Tester
                        e.foc = if e.ask { 2 } else { 1 };
                    }
                    dirty = true;
                }
                Ev::Remote(l) => {
                    st.remote(&l);
                    dirty = true;
                }
                // traité après les événements (état net::REVOKED, vérifié à chaque tour)
                Ev::Revoked => dirty = true,
                Ev::SrvAccess(t, s, m) => {
                    st.on_access(&t, &s, m);
                    dirty = true;
                }
                Ev::Admin(r) => {
                    st.adm.load(r);
                    dirty = true;
                }
                Ev::Prefs(dev, v, t, m) => {
                    if dev == st.c.dev {
                        st.apply_prefs(v, t, m);
                        dirty = true;
                    }
                }
                Ev::SrvTest(t, r) => {
                    if let Some(e) = st.sed.as_mut().filter(|e| net::srv_norm(&e.text) == t) {
                        e.result(r);
                    }
                    dirty = true;
                }
                Ev::ImeText(t) => {
                    if st.tab == 3 && st.ime_open {
                        st.sq = t.chars().take(120).collect();
                        st.ime_typed();
                    }
                    dirty = true;
                }
                Ev::ImeDone(search) => {
                    st.ime_open = false;
                    if st.tab == 3 && search && !st.sq.trim().is_empty() {
                        let q = st.sq.clone();
                        st.ime_search(q);
                    }
                    dirty = true;
                }
                Ev::Voice(s, t, lvl) => {
                    st.on_voice(s, t, lvl);
                    dirty = true;
                }
                Ev::Update(path, name) => {
                    st.update = Some((path, name));
                    st.upd_busy = false;
                    st.changelog = None;
                    yt::fetch_changelog(&st.c);
                    dirty = true;
                }
                Ev::Changelog(t) => {
                    st.changelog = Some(t);
                    dirty = true;
                }
                Ev::UpdChecked(m) => {
                    st.upd_busy = false;
                    st.toast(m);
                    dirty = true;
                }
                Ev::Unhide(id) => {
                    st.hidden.remove(&id);
                    dirty = true;
                }
                Ev::Msg(s) => {
                    st.toast(s);
                    dirty = true;
                }
                Ev::Sb(id, sb) => {
                    if st.playing_id.as_deref() == Some(id.as_str()) {
                        st.sb = Some((id, sb));
                    }
                }
                Ev::Next(id, items, auto) => {
                    if st.playing_id.as_deref() == Some(id.as_str()) {
                        st.sugg = items.into_iter().filter(|x| !st.sb_hide(&x.id, "sugg")).collect();
                        st.sugg_auto = auto;
                        dirty = true;
                    }
                }
                Ev::Shorts(ids, cont, append) => {
                    // menu parti ailleurs pendant le chargement : on oublie
                    if st.reel && st.rail && st.ri != 2 && st.playing.is_none() {
                        st.reel = false;
                    }
                    if st.reel {
                        let start = !append || st.rlist.is_empty();
                        if append {
                            for id in ids {
                                if !st.rlist.contains(&id) {
                                    st.rlist.push(id);
                                }
                            }
                        } else {
                            st.rlist = ids;
                        }
                        st.rcont = cont;
                        if start && !st.rlist.is_empty() && st.playing.is_none() {
                            st.play_reel(0);
                        }
                        dirty = true;
                    }
                }
                Ev::DecFail => {
                    if let Some(id) = st.playing_id.clone().filter(|_| st.playing.is_some()) {
                        // 2e échec en 1 min pour la même vidéo : la mémoire vidéo de la TV ne suffit plus pour cette
                        // définition ; relance une qualité en dessous (1080p au plus) au lieu de recommencer sans fin
                        let n = match &st.decfails {
                            Some((i, n, t)) if *i == id && t.elapsed() < Duration::from_secs(60) => n + 1,
                            _ => 1,
                        };
                        st.decfails = Some((id.clone(), n, st.decfails.as_ref().filter(|d| d.0 == id && n > 1).map_or_else(Instant::now, |d| d.2)));
                        if n >= 2 {
                            let h = st.res.get(&id).map_or(2160, |r| r.0.h.min(r.0.w));
                            let lower = if h > 1080 { 1080 } else if h > 720 { 720 } else { 480 };
                            if n > 5 || h <= 480 {
                                crate::l!("décodeur indisponible : {id} abandonnée");
                                st.stop_playing();
                                st.toast("La TV n'arrive pas à décoder cette vidéo pour l'instant");
                                dirty = true;
                                continue;
                            }
                            crate::l!("décodeur indisponible ({n}e fois) : {id} relancée en {lower}p");
                            // la mémoire 4K ne revient pas d'elle-même (bloquée dans le service des décodeurs de la TV) :
                            // vidéos suivantes directement en 1080p pendant 15 min, puis nouvel essai en 4K
                            if h > 1080 {
                                st.hires_off = Some(Instant::now() + Duration::from_secs(900));
                            }
                            st.q_force = Some((id.clone(), lower));
                            st.res.remove(&id);
                            st.toast(format!("Vidéo relancée en {lower}p (mémoire vidéo de la TV insuffisante)"));
                        }
                        crate::l!("décodeur indisponible : surface vidéo recréée, relance de {id}");
                        // panne en cours de lecture (après un saut) : reprise au même endroit
                        let pos = crate::play_pos_ms().unwrap_or(0);
                        if pos > 1000 {
                            st.cast_at = Some((id.clone(), pos));
                        }
                        let (reel, at) = (st.reel, st.playing.as_ref().and_then(|p| p.at));
                        st.stop_playing();
                        st.reel = reel;
                        st.fresh_surface();
                        st.replay = Some((id, at));
                        dirty = true;
                    }
                }
                Ev::CcRefresh(id, tr) => {
                    if st.cc_for.as_deref() == Some(id.as_str()) && st.cc_tracks != tr {
                        // ligne sélectionnée du menu gardée sur la même piste (ou « Désactivés »)
                        if st.sheet == 1 {
                            let cur = st.sheet_i.checked_sub(1).and_then(|p| st.cc_tracks.get(p)).map(|t| t.0);
                            st.sheet_i = cur.and_then(|c| tr.iter().position(|t| t.0 == c)).map_or(0, |p| p + 1);
                        }
                        st.cc_tracks = tr;
                        dirty = true;
                    }
                }
                Ev::CcList(id, tr) => {
                    if st.cc_for.as_deref() == Some(id.as_str()) {
                        // choix mémorisé : même langue, piste manuelle de préférence ; « langue étrangère » : seulement
                        // quand la langue parlée (piste automatique de YouTube) n'est pas la langue préférée
                        let lang_of = |l: &str| l.split('-').next().unwrap_or("").to_owned();
                        let want = match st.pref("cc_auto") {
                            "never" => String::new(),
                            "foreign" => {
                                let mine = Some(st.pref("cc_lang")).filter(|l| !l.is_empty()).unwrap_or("fr").to_owned();
                                let spoken = tr.iter().find(|t| t.3).map(|t| lang_of(&t.1));
                                if spoken.is_some_and(|s| s != mine) { mine } else { String::new() }
                            }
                            _ => st.pref("cc").to_owned(),
                        };
                        if !want.is_empty() && want != "off" {
                            let pick = tr.iter().filter(|t| t.1.split('-').next() == Some(want.as_str())).min_by_key(|t| t.3).map(|t| t.0);
                            if let Some(i) = pick {
                                st.cc_sel = Some(i);
                                yt::fetch_cc(&st.c, &id, i);
                            }
                        }
                        st.cc_tracks = tr;
                        dirty = true;
                    }
                }
                Ev::CcText(id, i, cues) => {
                    if st.cc_for.as_deref() == Some(id.as_str()) && st.cc_sel == Some(i) {
                        st.cues = cues;
                        dirty = true;
                    }
                }
                Ev::Ended if st.reel => {
                    // les Shorts tournent en boucle, sur place (ou défilement automatique)
                    st.reel_ended();
                    dirty = true;
                }
                // fin d'un aperçu (aucune lecture en cours) : rien à enchaîner
                Ev::Ended if st.playing.is_none() => {}
                // minuteur « fin de la vidéo » : on s'arrête là
                Ev::Ended if st.sleep_end => {
                    st.sleep_end = false;
                    st.note_pos(true);
                    st.save_pos();
                    st.stop_playing();
                    st.toast("Minuteur : lecture arrêtée");
                    dirty = true;
                }
                Ev::Cast(l) => {
                    if gl.is_none() && l.starts_with("p\t") {
                        crate::l!("cast : vidéo reçue appli en arrière-plan, retour au premier plan");
                        st.cast_wait = Some(l);
                        crate::jv::front();
                    } else {
                        st.on_cast(&l);
                    }
                    dirty = true;
                }
                Ev::LoginQr(n, m) => {
                    st.login_qr = Some((n, m));
                    dirty = true;
                }
                Ev::WebQr(n, m) => {
                    st.web_qr = Some((n, m));
                    dirty = true;
                }
                Ev::WebCode(r) => {
                    match r {
                        Ok(x) => st.web_link = Some(x),
                        Err(e) => st.toast(format!("Liaison impossible : {e}")),
                    }
                    dirty = true;
                }
                Ev::WebState(n) => {
                    // compte tout juste ajouté dont la session web est déjà liée (autre TV) : pas d'étape 2
                    if let (Some(x), true) = (&n, st.link_scr && st.link_step) {
                        st.toast(format!("Historique YouTube : session de « {x} » déjà liée"));
                        st.link_scr = false;
                        st.link_step = false;
                        st.web_link = None;
                    }
                    // la TV ne garde plus de cookies : la session est celle du compte, sur le serveur
                    st.web_cookie = n.as_ref().map(|_| String::new());
                    if n.is_some() {
                        st.web_bad = false;
                    }
                    if n != st.web_name {
                        match &n {
                            Some(x) => {
                                let _ = std::fs::write(format!("{}/webname.txt", st.c.files), x);
                            }
                            None => {
                                let _ = std::fs::remove_file(format!("{}/webname.txt", st.c.files));
                            }
                        }
                        st.web_name = n;
                    }
                    dirty = true;
                }
                Ev::WebExpired(e) => {
                    // pas de message : le point rouge des Paramètres (menu de gauche) suffit
                    if !st.web_bad {
                        st.web_bad = true;
                        println!("historique : session web expirée ({e})");
                        dirty = true;
                    }
                }
                Ev::WebName(r) => {
                    match r {
                        Ok(n) => {
                            st.web_bad = false;
                            st.web_link = None;
                            st.link_scr = false;
                            st.link_step = false;
                            st.web_cookie = Some(String::new());
                            let _ = std::fs::write(format!("{}/webname.txt", st.c.files), &n);
                            st.toast(format!("Historique YouTube : session de « {n} » liée"));
                            st.web_name = Some(n);
                            st.pcache.remove("FEhistory");
                        }
                        Err(e) => {
                            st.toast(format!("Session web refusée : {e}"));
                        }
                    }
                    dirty = true;
                }
                Ev::CastCode(c) => {
                    match c.as_deref() {
                        Some("oublié") => st.toast("Appareils oubliés : associez-les de nouveau pour caster"),
                        Some(_) => st.cast_code = c,
                        None => st.toast("Code indisponible : serveur ou YouTube injoignable"),
                    }
                    dirty = true;
                }
                Ev::PrevRes(id, r) => {
                    if let Some(p) = st.pv.as_mut().filter(|p| p.id == id) {
                        p.res = Some(r);
                    }
                }
                Ev::Ended => {
                    st.note_pos(true);
                    st.save_pos();
                    st.ended = true;
                    // navigation en cours : la sélection reste où elle est
                    if !st.es_nav {
                        st.es_foc = if st.es.is_empty() { yt::ES_CARD } else { 0 };
                    }
                    dirty = true;
                    // lecture en boucle : la même vidéo depuis le début
                    if st.looping.is_some() && st.looping == st.playing_id {
                        if let Some(id) = st.playing_id.clone() {
                            st.play_next(id);
                            dirty = true;
                            continue;
                        }
                    }
                    if st.upnext.is_none() && st.qpos + 1 < st.queue.len() && st.playing_id.as_deref() == st.queue.get(st.qpos).map(|s| s.as_str()) {
                        st.qpos += 1;
                        let id = st.queue[st.qpos].clone();
                        st.play_next(id);
                        dirty = true;
                        continue;
                    }
                    // lecture automatique : le compte à rebours a commencé avant la fin ; arrivé ici, on enchaîne
                    if let Some((it, _, stop)) = st.upnext.clone() {
                        if !stop {
                            st.upnext = None;
                            st.play_next(it.id);
                            dirty = true;
                            continue;
                        }
                    }
                    // rien à enchaîner : retour à l'écran précédent (réglage), sinon la dernière image reste
                    if st.pref("end_exit") == "1" && !st.es_nav {
                        st.stop_playing();
                        dirty = true;
                    }
                }
                Ev::SubsPage(p) => {
                    // « Tous » affiché tant que l'utilisateur n'a pas choisi une chaîne
                    let first = st.spage.is_none();
                    if first || st.ssel == 0 {
                        st.srows = st.filt(p.all.clone(), "subs");
                    }
                    // sous-écran de recherche ouvert : la liste filtrée reste, la liste complète est remplacée
                    let mut p = p;
                    if !st.sub_q.is_empty() {
                        if let Some(old) = st.spage.as_ref() {
                            st.sub_full = Some(std::mem::replace(&mut p.list, old.list.clone()));
                        }
                    }
                    st.spage = Some(p);
                    if first && st.tab == 1 {
                        st.sin = true;
                        st.reset_focus();
                    }
                    dirty = true;
                }
                Ev::SubTab(tok, rows, hd) => {
                    if !hd.0.is_empty() {
                        st.shead.insert(tok.clone(), hd);
                    }
                    let rows = st.filt(rows, "subs");
                    let cur = st.spage.as_ref().and_then(|p| p.list.get(st.ssel)).map(|e| e.tok.clone());
                    if cur.as_deref() == Some(tok.as_str()) && st.tab == 1 {
                        st.srows = rows.clone();
                        let sin = st.sin;
                        st.reset_focus();
                        st.sin = sin;
                    }
                    st.stabs.insert(tok, rows);
                    dirty = true;
                }
                Ev::Suggest(q, v) => {
                    if q == st.sq {
                        st.ssug = v;
                        let n = st.slist().len();
                        st.sli2 = st.sli2.min(n.saturating_sub(1));
                        dirty = true;
                    }
                }
                Ev::SearchCont(q, tok) => {
                    if q == st.sq {
                        st.smore = tok;
                        st.sbusy = false;
                    }
                }
                Ev::SearchMore(q, rows, tok) => {
                    if q == st.sq && st.tab == 3 {
                        st.sbusy = false;
                        st.smore = tok;
                        for r in rows {
                            match st.sres.last_mut() {
                                Some(l) if l.title == r.title => l.items.extend(r.items),
                                _ => st.sres.push(r),
                            }
                        }
                        let n = st.rows().len();
                        st.cols.resize(n, 0);
                        dirty = true;
                    }
                }
                Ev::Search(q, rows) => {
                    if q == st.sq && st.tab == 3 {
                        // recherche automatique pendant la saisie : les vidéos s'affichent sous le clavier,
                        // la sélection reste sur le clavier
                        let quiet = st.squiet == q;
                        st.squiet.clear();
                        st.sres = split_rows(st.filt(rows, "search"));
                        if !quiet {
                            st.sfoc = if st.sres.is_empty() { 1 } else { 2 };
                        }
                        st.reset_focus();
                        let n = st.slist().len();
                        st.sli2 = st.sli2.min(n.saturating_sub(1));
                        if st.sres.is_empty() && !quiet {
                            st.toast("Aucun résultat");
                        }
                        dirty = true;
                    }
                }
                Ev::HistState(p) => {
                    // juste après un clic, la page du site met un moment à suivre : l'état choisi reste affiché
                    if st.hist_act.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
                        st.hpaused = p;
                    }
                    dirty = true;
                }
                Ev::HomeNudge(n) => {
                    st.home_nudge = n;
                    dirty = true;
                }
                Ev::SubsNone(n) => {
                    st.subs_none = n;
                    dirty = true;
                }
                Ev::PageToks(b, t) => {
                    if let Some(p) = st.lstack.iter_mut().find(|p| p.b == b) {
                        p.rmore = t;
                        p.rbusy.clear();
                    }
                }
                Ev::PageRowMore(b, title, items, next) => {
                    let add: Vec<Item> = if b.starts_with("VL") { items } else { st.filt(vec![Row { title: title.clone(), items }], yt::sbv_place(&b)).into_iter().flat_map(|r| r.items).collect() };
                    if let Some(p) = st.lstack.iter_mut().find(|p| p.b == b) {
                        p.rbusy.remove(&title);
                        if next.is_empty() {
                            p.rmore.remove(&title);
                        } else {
                            p.rmore.insert(title.clone(), next);
                        }
                        let vt = format!("\u{6}{title}");
                        let have: HashSet<String> = p.rows.iter().filter(|r| r.title == title || r.title == vt).flat_map(|r| r.items.iter().map(|x| x.id.clone())).collect();
                        let add: Vec<Item> = add.into_iter().filter(|x| !have.contains(&x.id)).collect();
                        if split_page(&b, Some(0)) {
                            split_push(&mut p.rows, Row { title: title.clone(), items: add });
                        } else if let Some(r) = p.rows.iter_mut().find(|r| r.title == title) {
                            r.items.extend(add);
                        }
                        let pc = p.clone();
                        if b.starts_with("FE") {
                            st.pcache.insert(b.clone(), (Instant::now(), pc));
                        }
                        dirty = true;
                    }
                }
                Ev::PageMore(b, mut rows, more) => {
                    wl_reels(&b, &mut rows);
                    if let Some(p) = st.lstack.iter_mut().find(|p| p.b == b) {
                        p.busy = false;
                        p.more = more;
                        let mut shift = None;
                        for r in rows {
                            if b == "FEhistory" {
                                shift = shift.or(hist_push(&mut p.rows, r));
                                continue;
                            }
                            match p.rows.last_mut() {
                                Some(l) if !l.title.is_empty() && l.title == r.title => l.items.extend(r.items),
                                _ => p.rows.push(r),
                            }
                        }
                        if b.starts_with("FEtopics_") && p.more.is_empty() && p.rows.last().is_none_or(|r| r.items.first().is_none_or(|x| x.id != "FErefresh")) {
                            p.rows.push(refresh_row());
                        }
                        if b != "FEhistory" && !b.starts_with("VL") {
                            p.rows = regroup(&b, std::mem::take(&mut p.rows));
                        }
                        let pc = p.clone();
                        // rangée de Shorts insérée au-dessus de la rangée regardée : le curseur la suit
                        if shift.is_some_and(|i| st.tab == 4 && st.lstack.last().is_some_and(|p| p.b == b) && st.r >= i) {
                            st.r += 1;
                        }
                        st.pcache.insert(b.clone(), (Instant::now(), pc));
                        if st.tab == 4 && st.lstack.last().is_some_and(|p| p.b == b) {
                            let n = st.rows().len();
                            st.cols.resize(n, 0);
                        }
                        dirty = true;
                    }
                }
                Ev::Page(b, title, rows, more) => {
                    // playlists : la liste telle quelle ; ailleurs, filtres de contenu
                    let mut rows = if b.starts_with("VL") { rows } else { st.filt(rows, yt::sbv_place(&b)) };
                    wl_reels(&b, &mut rows);
                    let mut rows = regroup(&b, rows);
                    if b == "FEhistory" {
                        let mut h = Vec::with_capacity(rows.len() * 2);
                        for r in rows {
                            hist_push(&mut h, r);
                        }
                        rows = h;
                    } else if split_page(&b, st.lstack.iter().position(|p| p.b == b)) {
                        // Shorts au-dessus des vidéos (Bibliothèque, rubriques)
                        let mut h = Vec::with_capacity(rows.len() * 2);
                        for r in rows {
                            split_push(&mut h, r);
                        }
                        rows = h;
                    }
                    // rubrique entière (pas de suite) : tuile « Actualiser » en dernière rangée (appli TV)
                    if b.starts_with("FEtopics_") && more.is_empty() && !rows.is_empty() {
                        rows.push(refresh_row());
                    }
                    // page revalidée (affichée depuis un cache périmé) : carte sélectionnée retenue pour la garder
                    let reval = st.reval.remove(&b) && st.tab == 4 && st.lstack.last().is_some_and(|p| p.b == b);
                    let keep_id = if reval { st.cur().map(|x| x.id.clone()) } else { None };
                    // rubrique préchargée (pas affichée) : rangée dans le cache des pages
                    let mut tmp = (st.prefetch.remove(&b) && !st.lstack.iter().any(|p| p.b == b)).then(|| yt::LPage { b: b.clone(), loading: true, ..Default::default() });
                    if let Some(p) = st.lstack.iter_mut().find(|p| p.b == b).or(tmp.as_mut()) {
                        // mix ouvert depuis sa carte : la vidéo de son image en premier (comme l'appli TV)
                        if let Some(seed) = p.pre.as_ref().and_then(|x| yt::mix_seed(&x.th)) {
                            // (une rangée par vidéo dans la réponse : la vidéo passe en tête de la première rangée)
                            if let Some(ri) = rows.iter().position(|r| r.items.iter().any(|x| x.id == seed)) {
                                let i = rows[ri].items.iter().position(|x| x.id == seed).unwrap_or(0);
                                let it = rows[ri].items.remove(i);
                                rows[0].items.insert(0, it);
                                rows.retain(|r| !r.items.is_empty() || !r.title.is_empty());
                            }
                        }
                        p.rows = rows;
                        p.more = more;
                        p.busy = false;
                        let chips: Vec<(String, String, bool)> = title
                            .split('\u{1}')
                            .nth(2)
                            .unwrap_or("")
                            .split('\u{3}')
                            .filter_map(|c| {
                                let f: Vec<&str> = c.split('\u{4}').collect();
                                (f.len() == 3).then(|| (f[0].to_owned(), f[1].to_owned(), f[2] == "1"))
                            })
                            .collect();
                        // page triée : la réponse ne redonne pas les boutons, on garde ceux de la page
                        if !chips.is_empty() {
                            p.chips = chips;
                        }
                        let title = if b.starts_with("VL") { title.split('\u{1}').take(3).collect::<Vec<_>>().join("\u{1}") } else { title };
                        let nt = if b.starts_with("VL") { title } else { title.split('\u{1}').next().unwrap_or("").to_owned() };
                        if !nt.is_empty() || !b.contains('~') {
                            p.title = nt;
                        }
                        p.loading = false;
                        if b.starts_with("FE") {
                            let pc = p.clone();
                            st.pcache.insert(b.clone(), (Instant::now(), pc));
                        }
                        if st.tab == 4 && st.lstack.last().is_some_and(|p| p.b == b) {
                            // revalidée : la même carte reste sélectionnée (sinon début de page)
                            let at = keep_id.as_ref().and_then(|id| st.rows().iter().enumerate().find_map(|(r, row)| row.items.iter().position(|x| &x.id == id).map(|c| (r, c))));
                            st.reset_focus();
                            if let Some((r, c)) = at {
                                st.r = r;
                                st.cols[r] = c;
                                st.ay.snap(r as f32);
                                st.ax[r].snap(c as f32);
                            }
                            // sous-page vide : la flèche retour est sélectionnée (OK suffit pour revenir)
                            if st.lib_sub() && st.rows().iter().all(|r| r.items.is_empty()) {
                                st.lback = true;
                            }
                        }
                        dirty = true;
                    }
                }
                Ev::Me(id, name) => {
                    // reconnexion par « Besoin d'aide ? » : même compte -> verrou retiré, retour à ses paramètres
                    if !st.unlock_back(&id) {
                        // compte connecté : en premier (le dernier utilisé à gauche)
                        let mut v = profiles(&st.c);
                        v.retain(|d| *d != st.c.dev);
                        v.insert(0, st.c.dev.clone());
                        save_profiles(&st.c, &v);
                        set_current(&st.c, &st.c.dev);
                        st.pinfo.clear();
                        st.want_avatar(&id);
                        st.me = Some((id, name));
                    }
                    // compte connecté (ajout terminé) : profils à jour dans le panneau d'administration
                    st.remote_send();
                    dirty = true;
                }
                Ev::Info(v) => {
                    if st.chan_for_video.as_deref() == Some(v.id.as_str()) {
                        st.chan_for_video = None;
                        let ch = v.ch.clone();
                        st.open_channel(&ch);
                    }
                    if st.playing_id.as_deref() == Some(v.id.as_str()) {
                        st.chapters = yt::chapters_of(&v);
                        st.chap_th = if v.chaps.len() >= 2 { v.chap_th.clone() } else { vec![] };
                        st.heat = v.heat.clone();
                        // vitesse retenue pour la chaîne (fiche arrivée après le début de la lecture)
                        if !v.ch.is_empty() && st.cur_ch != v.ch {
                            st.cur_ch = v.ch.clone();
                            let sp = st.chan_speed(&v.ch);
                            if st.playing.as_ref().is_some_and(|p| !p.live) && !st.reel {
                                st.speed = sp;
                                crate::set_speed(sp);
                                if (sp - 1.0).abs() > 0.01 {
                                    st.toast(format!("Vitesse {}× (retenue pour cette chaîne)", format!("{sp}").replace('.', ",")));
                                }
                            }
                        }
                        // vidéo absente des rangées (cast, lien) : titre pris dans la fiche
                        if let Some(p) = st.playing.as_mut().filter(|p| p.title.is_empty()) {
                            p.title = v.title.clone();
                        }
                        let ch = v.ch.clone();
                        st.want_avatar(&ch);
                        st.info = Some(v);
                    }
                    dirty = true;
                }
                Ev::Avatar(ch, w, h, px) => {
                    if let Some(g) = gl.as_ref() {
                        let sz = (w * h * 4).max(0) as usize;
                        if let Some(old) = st.avatars.insert(ch.clone(), g.tex_rgb(w, h, &px)) {
                            g.tex_free(old);
                        }
                        if let Some((o, _)) = st.av_meta.insert(ch, (sz, Instant::now())) {
                            st.av_bytes = st.av_bytes.saturating_sub(o);
                        }
                        st.av_bytes += sz;
                        // budget dépassé : les images les plus anciennes sont libérées (redemandées si on les revoit)
                        if st.av_bytes > img_budget() {
                            let mut v: Vec<(String, usize, Instant)> = st.av_meta.iter().map(|(k, (s, t))| (k.clone(), *s, *t)).collect();
                            v.sort_by_key(|x| x.2);
                            let goal = img_budget() * 3 / 4;
                            for (k, s, t) in v {
                                if st.av_bytes <= goal || t.elapsed() < Duration::from_secs(5) {
                                    break;
                                }
                                if let Some(tx) = st.avatars.remove(&k) {
                                    g.tex_free(tx);
                                }
                                st.av_meta.remove(&k);
                                st.avatar_asked.remove(&k);
                                st.av_bytes -= s;
                            }
                        }
                        dirty = true;
                    } else {
                        // arrivée avant l'écran (compte en cache disque) : on la redemandera
                        st.avatar_asked.remove(&ch);
                    }
                }
                Ev::Replies(id, v) => {
                    if st.creplies_for == id {
                        st.creplies = v;
                        st.crwrap.clear();
                        dirty = true;
                    }
                }
                Ev::Comments(id, v, next, append) => {
                    if st.cm_vote.is_empty() {
                        if let Ok(s) = std::fs::read_to_string(format!("{}/cmvote.txt", st.c.files)) {
                            st.cm_vote = s.lines().filter_map(|l| l.split_once('\t')).filter_map(|(k, v)| Some((k.to_owned(), v.parse().ok()?))).collect();
                        }
                    }
                    if st.comments_for.as_deref() == Some(id.as_str()) {
                        if append {
                            st.comments.extend(v);
                        } else {
                            st.comments = v;
                        }
                        st.cnext = next;
                        st.after_comments();
                        dirty = true;
                    }
                }
                Ev::Chan(k) => {
                    if st.chan.as_ref().is_some_and(|c| c.id == k.id) {
                        let b = k.banner.clone();
                        st.want_banner(&b);
                        st.hb = if k.mix.is_some() { 0 } else if k.own { 2 } else { 1 };
                        st.chan_rows = split_rows(st.filt(yt::chan_rows(&k), "chan"));
                        // page d'un jeu : la sélection commence sur la première vidéo (appli TV)
                        let game = k.game && !st.chan_rows.is_empty();
                        st.chan = Some(k);
                        st.reset_focus();
                        if game {
                            st.hdr = false;
                        }
                        dirty = true;
                    }
                }
                Ev::Subs(v, net) => {
                    let keep = st.tab == 1 || st.home.is_empty();
                    let fid = if keep { st.cur().map(|x| x.id.clone()) } else { None };
                    st.subs = st.filt(subs_rows(&v), "subs");
                    if net && st.login.take().is_some() {
                        st.after_login();
                    }
                    if keep {
                        st.reset_focus();
                        if let Some(f) = fid {
                            for (k, r) in st.subs.iter().enumerate() {
                                if let Some(j) = r.items.iter().position(|x| x.id == f) {
                                    st.r = k;
                                    st.cols[k] = j;
                                    st.ay.snap(k as f32);
                                    st.ax[k].snap(j as f32);
                                }
                            }
                        }
                    }
                    dirty = true;
                }
                Ev::Home(rows, net) => {
                    let first_home = st.home.is_empty();
                    st.home = st.filt(rows, "home");
                    if net {
                        st.home_err = None;
                        if st.login.take().is_some() {
                            st.after_login();
                        }
                    }
                    if st.tab == 0 && (first_home || st.cols.len() != st.home.len()) {
                        st.reset_focus();
                    }
                    dirty = true;
                }
                Ev::HomeErr(e) => {
                    crate::l!("accueil indisponible : {e}");
                    st.home_err = Some(if e.contains("scope") || e.contains("403") { "Accueil recommandé indisponible : abonnements affichés".into() } else { format!("Accueil : {e}") });
                    if st.home.is_empty() && st.tab == 0 && st.cols.len() != st.subs.len() {
                        st.reset_focus();
                    }
                    dirty = true;
                }
                Ev::Login(code, url) => {
                    // TV non connectée : le fil en cache ne doit pas masquer l'écran de code
                    st.home.clear();
                    st.subs.clear();
                    st.rail = false;
                    // fond de l'écran de connexion de l'appli TV
                    st.want_banner(yt::LINK_BG);
                    // QR code de google.com/device sans le code : avec « ?user_code= », Google le fait confirmer puis
                    // le perd et le redemande (saisi une fois ici, puis connexion directe)
                    let newc = st.login.as_ref().map(|l| &l.0) != Some(&code);
                    if newc {
                        st.login_qr = None;
                        if !code.is_empty() && !url.is_empty() {
                            yt::fetch_qr(&st.c, &url);
                        }
                    }
                    st.login = Some((code, url));
                    // nouveau code : le panneau d'administration l'affiche (ajout d'un compte à distance)
                    if newc {
                        st.remote_send();
                    }
                    dirty = true;
                }
                Ev::ThumbFail(id) => {
                    st.want.remove(&id);
                    let e = st.thumb_retry.entry(id).or_insert((Instant::now(), 0));
                    *e = (Instant::now(), e.1 + 1);
                    if st.thumb_retry.len() > 2000 {
                        st.thumb_retry.clear();
                    }
                }
                Ev::Thumb(id, w, h, px) => {
                    st.want.remove(&id);
                    st.thumb_retry.remove(&id);
                    if id.starts_with("s/") && px.len() >= 4 {
                        let n = (px.len() / 4).max(1);
                        let step = (n / 400).max(1);
                        // couleur du fond d'un Short : moyenne pondérée par la saturation (les pixels colorés
                        // comptent plus que les gris), puis saturation renforcée : fonds plus variés, comme YouTube
                        let (mut r, mut g, mut b, mut k) = (0f32, 0f32, 0f32, 0f32);
                        for i in (0..n).step_by(step) {
                            let (pr, pg, pb) = (px[i * 4] as f32, px[i * 4 + 1] as f32, px[i * 4 + 2] as f32);
                            let w = 0.08 + (pr.max(pg).max(pb) - pr.min(pg).min(pb)) / 255.0;
                            r += pr * w;
                            g += pg * w;
                            b += pb * w;
                            k += w;
                        }
                        let k = k.max(1e-3) * 255.0;
                        let (r, g, b) = (r / k, g / k, b / k);
                        let l = 0.3 * r + 0.59 * g + 0.11 * b;
                        let sat = |c: f32| (l + (c - l) * 1.6).clamp(0.0, 1.0);
                        st.tcol.insert(id.clone(), [sat(r), sat(g), sat(b), 1.0]);
                        dirty |= st.reel;
                    }
                    if gl.is_some() && !st.tex.contains_key(&id) {
                        st.tex_q.push_back((id, w, h, px));
                    }
                }
                Ev::Recover => st.recover(),
                Ev::Refetched(id, r, t) => {
                    if st.playing_id.as_deref() == Some(id.as_str()) && st.playing.is_some() {
                        crate::l!("lecture {id} relancée à {:.1} s (adresses neuves)", t as f64 / 1000.0);
                        st.res.insert(id.clone(), (r.clone(), Instant::now()));
                        net::note_origin(&st.c.srv, &id, &st.c.dev, &st.caps(), [Some(r.v.as_str()), Some(r.a.as_str())]);
                        let live = r.v.contains("&live=1");
                        crate::play_urls(r.v, r.a);
                        // direct : bord du direct (pas de position dans un fichier)
                        if t > 0 && !live {
                            crate::play_start_at(t);
                        }
                        // relancée en lecture (start remet la pause à zéro)
                        st.paused = false;
                    }
                }
                Ev::Resolved(id, r, go) => {
                    st.res.insert(id.clone(), (r.clone(), Instant::now()));
                    // Short suivant : début de ses flux préchargé pendant qu'on regarde le courant
                    if !go && st.reel && st.rlist.get(st.ridx + 1) == Some(&id) {
                        crate::prefetch_only(r.clone());
                    }
                    if st.playing_id.as_deref() == Some(id.as_str()) {
                        st.sync_track_sel();
                    }
                    if go && st.pending_play.as_ref().is_some_and(|p| p.0 == id) {
                        let at = st.pending_play.take().and_then(|p| p.1);
                        crate::l!("lecture {id} (résolue à la demande)");
                        st.start_play(&id, r.dur, r.v, r.a, at);
                        dirty = true;
                    } else if !go && st.playing.is_none() && st.cur().is_some_and(|x| x.id == id) {
                        // toujours sélectionnée : décodeur prêt et début des flux préchargé avant le clic
                        st.prepared = Some(id.clone());
                        crate::prepare(r);
                    }
                }
                Ev::Stopped => {
                    if st.playing.is_some() {
                        st.note_pos(false);
                        st.save_pos();
                    }
                    st.prepared = None;
                    st.stopped_at = Instant::now();
                    if st.reel && st.replay.is_none() && st.wait_gen.is_none() {
                        st.reel = false;
                        crate::jv::vr(0, 0, 1920, 1080, 0);
                    }
                    if st.playing.take().is_some() {
                        st.paused = false;
                        dirty = true;
                    }
                }
                Ev::Err(e) => {
                    st.toast(e);
                    dirty = true;
                }
            }
        }
        // suggestions : demandées 250 ms après la dernière touche
        // écran de fin : redessin quand ses éléments apparaissent ou disparaissent (dernières secondes)
        if st.playing.is_some() || st.es_shown {
            let v = st.es_visible();
            if v != st.es_shown {
                st.es_shown = v;
                dirty = true;
            }
        }
        // vidéo suivante : la carte « À suivre » apparaît N s avant la fin (réglage), et à 0 on enchaîne
        st.upnext_tick(&mut dirty);
        // statistiques pour les geeks : mises à jour chaque seconde
        if st.geek && st.playing.is_some() && st.geek_t.elapsed() >= Duration::from_secs(1) {
            st.geek_t = Instant::now();
            st.geek_sample();
            dirty = true;
        }
        // horloge : redessin quand la minute change
        if st.pref("clock") != "0" {
            let m = yt::local_hm().1;
            if m != st.clock_min {
                st.clock_min = m;
                dirty = true;
            }
        }
        if st.sask && st.focus_at.elapsed() >= Duration::from_millis(250) {
            st.sask = false;
            st.ask_suggest();
        }
        // dès 4 caractères : recherche relancée à chaque nouvelle lettre (après 300 ms sans frappe)
        if st.sauto && st.focus_at.elapsed() >= Duration::from_millis(300) {
            st.sauto = false;
            st.auto_search();
        }
        if st.spend && st.focus_at.elapsed() >= Duration::from_millis(300) {
            st.spend = false;
            st.select_sub();
            dirty = true;
        }
        // recherche différée : on regroupe les appuis successifs
        // rangée des chapitres : apparaît 1 s après le dernier appui de l'avance rapide
        if let Some((_, at)) = st.seek.filter(|_| st.seek_wait && st.scrub_min && !st.chapters.is_empty()) {
            if at.elapsed() >= Duration::from_millis(500) && st.strip_at != Some(at) {
                st.strip_at = Some(at);
                dirty = true;
            }
        }
        // (touches média, chapitres, moment fort : appliquée 600 ms après le dernier appui ; flèches : attend OK)
        if let Some((_, at)) = st.seek {
            if !st.seek_wait && at.elapsed() >= Duration::from_millis(600) {
                st.do_seek();
                st.show_ov();
                dirty = true;
            }
        }
        if st.toast.as_ref().is_some_and(|t| t.1.elapsed() > Duration::from_secs(3)) {
            st.toast = None;
            dirty = true;
        }
        if st.playing.is_some() && !st.skips.is_empty() && st.seek.is_none() && (!st.paused || st.sb_prompt.is_some()) {
            if st.check_skip() {
                dirty = true;
            }
        }
        // sous-titres : on redessine quand le texte à l'écran change
        if st.playing.is_some() && !st.cues.is_empty() {
            let k = st.cue_key();
            if k != st.cue_last {
                st.cue_last = k;
                dirty = true;
            }
        }
        // mise à jour : plus installée d'office, mais signalée dans le menu (pastille) et installée depuis sa page
        // position de reprise notée toutes les 5 s (écrite toutes les 30 s et à l'arrêt)
        if st.playing.is_some() && st.pos_at.elapsed() >= Duration::from_secs(5) && st.seek.is_none() {
            st.pos_at = Instant::now();
            st.note_pos(false);
            if st.pos_at.duration_since(st.pos_written).as_secs() >= 30 {
                st.pos_written = st.pos_at;
                st.save_pos();
            }
        }
        // nouvelle surface vidéo prête : on lance la vidéo en attente
        if st.wait_gen.is_some_and(|g| crate::surf_gen() != g && crate::vwin_ready()) {
            st.wait_gen = None;
            if let Some((id, at)) = st.replay.take() {
                st.play(id, at);
            }
            dirty = true;
        }
        if st.start_pending && crate::vwin_ready() && st.picker.is_none() {
            st.start_pending = false;
            if auto.is_none() {
                st.open_start();
                dirty = true;
            }
        }
        if let Some(id) = auto.take_if(|_| crate::vwin_ready()) {
            st.play(id, None);
            dirty = true;
        }
        // vidéo demandée par Android TV : une fois le compte choisi
        if st.open_req.is_some() && st.picker.is_none() && st.sed.is_none() && gl.is_some() && crate::vwin_ready() {
            let id = st.open_req.take().unwrap_or_default();
            if st.playing.is_some() {
                st.stop_playing();
            }
            // chaîne de l'écran d'accueil : sa rubrique
            if let Some(k) = id.strip_prefix("sec:") {
                let sec = match k {
                    "home" => Some(R_HOME),
                    "subs" => Some(R_SUBS),
                    "shorts" => Some(2),
                    "lib" | "continue" => Some(R_LIB),
                    "hist" => Some(R_HIST),
                    "wl" => Some(R_WL),
                    "gaming" => Some(5),
                    "podcasts" => Some(6),
                    "live" => Some(7),
                    "music" => Some(8),
                    "news" => Some(9),
                    "sports" => Some(10),
                    _ => None,
                };
                if let Some(s) = sec {
                    st.open_section(s);
                    st.rail = false;
                }
            } else {
                st.play(id, None);
            }
            dirty = true;
        }
        st.home_more_tick();

        st.page_row_more_tick();
        dirty |= st.tick_preview(animating);
        dirty |= st.tick_fstep();
        dirty |= st.tick_saver();
        dirty |= st.tick_live_speed();
        if st.cast_wait.is_some() && gl.is_some() && crate::vwin_ready() {
            let l = st.cast_wait.take().unwrap_or_default();
            st.on_cast(&l);
            dirty = true;
        }
        if st.prefetch_at.is_some_and(|t| Instant::now() >= t) {
            st.prefetch_at = None;
            st.prefetch_sections();
        }
        if st.rail && !st.rail_acct && st.rail_hover.is_some_and(|t| t.elapsed() >= Duration::from_millis(160)) {
            st.rail_hover = None;
            st.preview_section();
            dirty = true;
        }
        let empty = st.playing.is_none()
            && st.picker.is_none()
            && st.login.is_none()
            && matches!(st.tab, 0 | 1 | 4)
            && !(st.tab == 1 && st.subs_none)
            && !(st.tab == 0 && st.home_nudge.is_some())
            && st.rows().is_empty()
            && (st.tab != 4 || st.lstack.last().is_some_and(|p| p.loading));
        if !empty {
            st.empty_since = None;
        } else if st.empty_since.is_none() {
            st.empty_since = Some(Instant::now());
        }
        st.cast_tick();
        st.ha_tick();
        // session web : vérifiée (et renouvelée) au démarrage puis toutes les heures, même sans regarder de vidéo
        // (invité : pas de session web, rien à vérifier)
        if st.web_checked.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) {
            st.web_checked = Some(Instant::now());
            if !st.c.dev.starts_with('g') {
                yt::web_check(&st.c);
            }
        }
        // code de liaison affiché (Paramètres) : la page du serveur l'a-t-elle utilisé ?
        if !st.link_scr && st.web_link.is_some() {
            st.web_link = None;
        }
        if let Some((_, code)) = st.web_link.clone().filter(|_| st.web_poll.elapsed() >= Duration::from_secs(3)) {
            st.web_poll = Instant::now();
            yt::web_status(&st.c, &code);
        }
        if st.sleep_at.is_some_and(|t| Instant::now() >= t) {
            st.sleep_at = None;
            if st.playing.is_some() {
                st.stop_playing();
                st.toast("Minuteur : lecture arrêtée");
                dirty = true;
            }
        }
        st.hist_tick();
        // préchargement : focus immobile depuis 300 ms -> URL résolues avant le clic
        if st.playing.is_none() && !st.rail && st.focus_at.elapsed() >= Duration::from_millis(300) && st.stopped_at.elapsed() >= Duration::from_secs(2) && st.wait_gen.is_none() {
            if let Some(id) = st.cur().map(|x| x.id.clone()) {
                match st.res.get(&id) {
                    None => st.resolve(id, false),
                    // déjà résolue : on prépare (une fois par focus)
                    Some((r, _)) if st.prepared.as_deref() != Some(id.as_str()) => {
                        st.prepared = Some(id.clone());
                        crate::prepare(r.clone());
                    }
                    _ => {}
                }
            }
        }
        // animations
        st.targets();
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.05);
        last = now;
        animating = st.step(dt);
        dirty |= animating;
        // entrée du menu masquée (page ouverte autrement) : on se place sur la première affichée
        if !st.rail && st.picker.is_none() {
            st.rail_acct = false;
        }
        if st.rail && !st.rail_order().contains(&st.ri) {
            st.ri = st.rail_order()[0];
        }
        st.sync_back();
        st.pair_sync();
        if let Some(g) = gl.as_mut() {
            // pendant la lecture : seulement quand l'écran change (suggestions affichées)
            // miniatures reçues : 3 envois au GPU par trame au plus (une rafale tenait toute une trame)
            for _ in 0..3 {
                let Some((id, w, h, px)) = st.tex_q.pop_front() else { break };
                if !st.tex.contains_key(&id) {
                    st.tex.insert(id, g.tex_rgba(w, h, &px));
                    dirty |= st.playing.is_none() || st.ov_visible();
                }
            }
            let ts = Instant::now();
            if st.playing.is_none() || dirty {
                st.sync_thumbs(g, &ttx);
            }
            let ts = ts.elapsed();
            if dirty {
                let td = Instant::now();
                FRAME.fetch_add(1, Relaxed);
                st.draw(g);
                let (all, pr) = (td.elapsed(), g.t_present);
                let cpu = all.saturating_sub(pr);
                if all > Duration::from_millis(40) {
                    crate::l!("dessin lent {} ms (préparation {} ms, envoi {} ms, miniatures {} ms)", all.as_millis(), cpu.as_millis(), pr.as_millis(), ts.as_millis());
                }
                // mesure : moyenne et pire trame toutes les 2 s d'animation
                PERF.with(|p| {
                    let mut p = p.borrow_mut();
                    p.0 += 1;
                    p.1 += cpu.as_micros() as u64;
                    p.2 = p.2.max(cpu.as_micros() as u64);
                    p.3 += pr.as_micros() as u64;
                    p.4 += ts.as_micros() as u64;
                    if p.5.elapsed() > Duration::from_secs(2) {
                        if p.0 > 10 {
                            let rss = std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1)?.parse::<usize>().ok()).unwrap_or(0) * 4 / 1024;
                            crate::l!("perf : {} trames en {} ms, préparation moy {} µs (pire {} µs), envoi moy {} µs, miniatures moy {} µs, mémoire {} Mo, images {} Mo{}", p.0, p.5.elapsed().as_millis(), p.1 / p.0, p.2, p.3 / p.0, p.4 / p.0, rss, st.av_bytes >> 20, if st.playing.is_some() { format!(" ; lecture, commandes {} ; actif : {}", st.ov_visible(), st.anim_why()) } else { String::new() });
                        }
                        *p = (0, 0, 0, 0, 0, Instant::now());
                    }
                });
                animating |= st.apan.v != st.apan.to || st.alist.v != st.alist.to;
                // glissements et coches lancés pendant ce dessin : trames suivantes enchaînées tout de suite
                // (sinon la boucle se rendort entre deux trames : ~10 images/s pendant la lecture)
                animating |= st.glides_busy() | st.chk_at.get().is_some_and(|t| t.elapsed() < Duration::from_millis(yt::CHK_MS + 40));
                dirty = false;
                if !st.drawn_once && !st.rows().is_empty() {
                    st.drawn_once = true;
                    st.prefetch_at = Some(Instant::now() + Duration::from_secs(3));
                    crate::l!("PREMIÈRE GRILLE AFFICHÉE {} ms", ms());
                }
            } else if !animating && st.playing.is_none() {
                // temps mort : caractères courants des tailles de texte vues, préparés d'avance (3 ms à la fois)
                warming = g.warm_glyphs(Duration::from_millis(3));
            }
        }
    }
}
