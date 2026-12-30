//! Fonctions « YouTube complet » de l'interface : barre du lecteur (chaîne, description, abonnement,
//! j'aime / je n'aime pas, commentaires), panneaux latéraux, page de chaîne.
//! Module enfant de `ui` : accède directement à l'état `St`.
use super::{BLACK, DIM, Ev, FOC, Item, Row, St, TXT, WHITE, send};
use crate::ic;
use crate::gl::{Gl, Rgba};
use crate::net;
use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::{Duration, Instant};

/// Index des boutons du lecteur (0 = barre de progression).
/// Encre d'un élément sous le bloc de sélection qui glisse (`blk`) : noire à mesure qu'il le couvre (bloc
/// plein ; un bloc translucide ne change pas l'encre).
pub(super) fn ink(h: Option<([f32; 4], f32)>, base: Rgba, q: [f32; 4]) -> Rgba {
    match h {
        Some((r, f)) => super::mix(base, BLACK, cover_k(Some(r), q) * ((f - 0.1) / 0.9).clamp(0.0, 1.0)),
        None => base,
    }
}

impl St {
    /// Bloc de sélection qui glisse (pages des Paramètres, menus déroulants) : position, taille, arrondi et opacité
    /// suivent. `from` : d'où il part quand il apparaît (entrée de gauche des Paramètres, bouton du menu…).
    /// `to` : (rectangle, arrondi, opacité). Renvoie (rectangle, opacité) pour `ink`.
    pub(super) fn blk(&self, gl: &mut Gl, g: &super::Glide, gr: &super::Glide, key: u64, from: Option<([f32; 4], f32)>, to: Option<([f32; 4], f32, f32)>) -> Option<([f32; 4], f32)> {
        let Some((q, rad, fill)) = to else {
            g.reset();
            gr.reset();
            return None;
        };
        let r = g.get_from(key, from.map(|f| f.0), q);
        let rf = gr.get_from(key, from.map(|f| [f.1, 1.0, 0.0, 0.0]), [rad, fill, 0.0, 0.0]);
        let f = rf[1].clamp(0.0, 1.0);
        let a = gl.alpha;
        gl.alpha = a * f;
        gl.rrect(r[0], r[1], r[2], r[3], rf[0].clamp(0.0, r[3] / 2.0), FOC);
        gl.alpha = a;
        Some((r, f))
    }

    /// `blk` d'une page de la colonne de droite des Paramètres (seulement quand on y est entré) : posé d'un coup en
    /// entrant (pas de glissement depuis la liste de gauche, décision du 12 déc.), puis glisse d'un élément à l'autre.
    pub(super) fn blk_set(&self, gl: &mut Gl, key: u64, to: Option<([f32; 4], f32, f32)>) -> Option<([f32; 4], f32)> {
        let to = if self.set_in { to } else { None };
        self.blk(gl, &self.ged, &self.gedr, key, None, to)
    }

    /// Sélection des boutons du haut : bloc plein qui glisse d'un bouton à l'autre. Vers la vidéo sélectionnée
    /// et retour : posée d'un coup, sans glissement (décision du 12 déc.). `btn` : bouton sélectionné (rectangle,
    /// arrondi). Renvoie la sélection affichée (encres des boutons).
    pub(super) fn top_glide(&self, gl: &mut Gl, key: u64, btn: Option<([f32; 4], f32)>) -> Option<[f32; 4]> {
        let Some((q, r)) = btn else {
            self.gtop.reset();
            self.gtopr.reset();
            return None;
        };
        let g = self.gtop.get(key, q);
        let rad = self.gtopr.get(key, [r, 0.0, 0.0, 0.0])[0];
        gl.rrect(g[0], g[1], g[2], g[3], rad.min(g[3] / 2.0), FOC);
        Some(g)
    }
}

/// Part (0 à 1) de l'élément `q` sous la sélection qui glisse `h` (rectangles x, y, l, h) : encre fondue.
pub(super) fn cover_k(h: Option<[f32; 4]>, q: [f32; 4]) -> f32 {
    let Some(h) = h else { return 0.0 };
    let ix = (h[0] + h[2]).min(q[0] + q[2]) - h[0].max(q[0]);
    let iy = (h[1] + h[3]).min(q[1] + q[3]) - h[1].max(q[1]);
    if ix <= 0.0 || iy <= 0.0 {
        return 0.0;
    }
    (ix * iy / (q[2] * q[3]).min(h[2] * h[3])).clamp(0.0, 1.0)
}

/// Durée de l'animation des coches (ms).
pub const CHK_MS: u64 = 320;
pub const B_CHAN: usize = 1;
pub const B_DESC: usize = 2;
pub const B_SUB: usize = 3;
pub const B_PREV: usize = 4;
pub const PLAY: usize = 5;
pub const B_NEXT: usize = 6;
pub const B_LIKE: usize = 7;
pub const B_DISLIKE: usize = 8;
pub const B_COMM: usize = 9;
pub const B_SAVE: usize = 10;
pub const B_CC: usize = 11;
pub const B_SET: usize = 12;
/// mode audio seul (musiques et podcasts seulement), après Paramètres
pub const B_AUDIO: usize = 13;
/// Boutons du lecteur qu'on peut masquer (Paramètres › Affichage › Boutons du lecteur) : (bouton, clé, nom, icône).
pub const BTN_KEYS: [(usize, &str, &str, u32); 12] = [
    (B_CHAN, "chan", "Chaîne", crate::ic::ACCOUNT_CIRCLE),
    (B_DESC, "desc", "Description", crate::ic::INFO),
    (B_SUB, "sub", "S'abonner", crate::ic::NOTIFICATIONS),
    (B_PREV, "prev", "Vidéo précédente", crate::ic::SKIP_PREVIOUS),
    (B_NEXT, "next", "Vidéo suivante", crate::ic::SKIP_NEXT),
    (B_LIKE, "like", "J'aime", crate::ic::THUMB_UP),
    (B_DISLIKE, "dislike", "Je n'aime pas", crate::ic::THUMB_DOWN),
    (B_COMM, "comm", "Commentaires et chat", crate::ic::CHAT),
    (B_SAVE, "save", "Enregistrer", crate::ic::BOOKMARK),
    (B_CC, "cc", "Sous-titres", crate::ic::CLOSED_CAPTION),
    (B_SET, "set", "Paramètres", crate::ic::SETTINGS),
    (B_AUDIO, "audio", "Mode audio seul", crate::ic::MUSIC_NOTE),
];

#[derive(Clone, Default)]
pub struct VInfo {
    pub id: String,
    pub ch: String,
    pub ch_name: String,
    pub subs: u64,
    pub subbed: bool,
    /// chaîne du compte lui-même : pas de bouton S'abonner
    pub own: bool,
    pub views: u64,
    pub likes: u64,
    /// « Je n'aime pas » (Return YouTube Dislike), si demandé
    pub dislikes: Option<u64>,
    pub rating: String,
    pub ts: i64,
    pub desc: Vec<String>,
    /// chapitres donnés par YouTube (début ms, titre) ; vide : ceux de la description, s'il y en a
    pub chaps: Vec<(i64, String)>,
    /// miniature de chaque chapitre (336×188)
    pub chap_th: Vec<String>,
    /// « les plus regardés » : intensités (0 à 1) le long de la vidéo
    pub heat: Vec<f32>,
    pub comments: u64,
    pub handle: String,
    pub title: String,
    /// catégorie YouTube (« 10 » = Musique)
    pub cat: String,
}

#[derive(Clone)]
pub struct Cmt {
    pub author: String,
    pub likes: u64,
    pub ts: i64,
    pub replies: u64,
    pub text: String,
    pub img: String,
    /// identifiant du commentaire (fil) : ses réponses
    pub id: String,
}

#[derive(Clone, Default)]
pub struct Chan {
    pub id: String,
    pub name: String,
    pub subs: u64,
    pub subbed: bool,
    /// chaîne du compte lui-même : pas de bouton S'abonner
    pub own: bool,
    pub count: u64,
    pub handle: String,
    pub items: Vec<Item>,
    /// page de l'appli TV : « 2,11 M d'abonnés », description, bannière, vidéo du mix, rangées
    pub subs_txt: String,
    pub desc: String,
    pub banner: String,
    pub mix: Option<String>,
    pub rows: Vec<Row>,
    /// « À propos » : date d'inscription (« 30 sept. 2017 »), nombre de vidéos, de vues
    pub joined: String,
    /// page d'un jeu (« Top des jeux en direct »)
    pub game: bool,
    pub videos: u64,
    pub views: u64,
}

/// Comme YouTube (tronqué, jamais arrondi) : 7512 -> « 7,5 k », 280040 -> « 280 k », 16900000 -> « 16 M ».
pub fn count(n: u64) -> String {
    let f = |v: u64, d: u64, u: &str| {
        let (i, r) = (v / d, v % d * 10 / d);
        if i < 10 && r > 0 { format!("{i},{r} {u}") } else { format!("{i} {u}") }
    };
    match n {
        0..1000 => n.to_string(),
        1000..1_000_000 => f(n, 1000, "k"),
        1_000_000..1_000_000_000 => f(n, 1_000_000, "M"),
        _ => f(n, 1_000_000_000, "Md"),
    }
}

/// « 280 k vues », « 1,2 M de vues »
pub fn views(n: u64) -> String {
    if n >= 1_000_000 { format!("{} de vues", count(n)) } else { format!("{} vues", count(n)) }
}

/// Vidéo de départ d'un mix de YouTube Music : son image (« Mix Récent »…) est
/// « music.youtube.com/image/mixart?r=<protobuf en base64> », où le champ 3 (0x1a, 11 octets) est l'identifiant de la
/// vidéo montrée. L'appli TV commence le mix par elle (la page de la playlist la donne parfois en 2e).
/// Mix ouvert depuis sa carte : (page, vidéo de son image), envoyée au serveur qui commence le mix par elle.
pub static MIX_SEED: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

fn note_mix_seed(b: &str, pre: &Option<Item>) {
    *MIX_SEED.lock().unwrap() = pre.as_ref().and_then(|x| mix_seed(&x.th)).map(|s| (b.to_owned(), s));
}

/// Roue de chargement de YouTube (paper-spinner, Material) : arc blanc qui tourne (un tour en 1 568 ms) en
/// s'allongeant jusqu'à 270° puis en se raccourcissant (cycle de 1 333 ms, courbe (0,4 ; 0 ; 0,2 ; 1)), chaque
/// cycle repartant 270° plus loin. Arc tracé en petits disques serrés (bouts arrondis).
pub fn spinner(gl: &mut Gl, cx: f32, cy: f32, r: f32, w: f32) {
    // (modulo : un f32 n'a pas la précision d'une date en ms)
    let t = (super::now_ms() % 5_332_000) as f32;
    let ease = |x: f32| {
        // cubic-bezier(0.4, 0, 0.2, 1) : recherche de u tel que x(u) = x, par dichotomie
        let bx = |u: f32| 3.0 * (1.0 - u) * (1.0 - u) * u * 0.4 + 3.0 * (1.0 - u) * u * u * 0.2 + u * u * u;
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..12 {
            let m = (lo + hi) / 2.0;
            if bx(m) < x { lo = m } else { hi = m }
        }
        let u = (lo + hi) / 2.0;
        3.0 * (1.0 - u) * u * u + u * u * u
    };
    let cyc = (t / 1333.0).floor();
    let c = (t % 1333.0) / 1333.0;
    let base = (cyc * 270.0) % 360.0 + 360.0 * ((t % 1568.0) / 1568.0);
    let (start, sweep) = if c < 0.5 {
        (base, 8.0 + 262.0 * ease(c * 2.0))
    } else {
        let e = ease((c - 0.5) * 2.0);
        (base + 262.0 * e, 270.0 - 262.0 * e)
    };
    let n = ((sweep.to_radians() * r) / 1.2).ceil().max(2.0) as usize;
    for k in 0..=n {
        let a = (start + sweep * k as f32 / n as f32).to_radians();
        gl.circle(cx + r * a.sin(), cy - r * a.cos(), w / 2.0, [1.0, 1.0, 1.0, 1.0]);
    }
}

pub fn mix_seed(th: &str) -> Option<String> {
    let r = th.split_once("mixart?r=")?.1.split('&').next()?;
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::with_capacity(r.len());
    for ch in r.bytes() {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => break,
        } as u32;
        bits = bits << 6 | v;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    let i = out.windows(2).position(|w| w == [0x1a, 0x0b])?;
    let id = std::str::from_utf8(out.get(i + 2..i + 13)?).ok()?;
    id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_').then(|| id.to_owned())
}

fn q(c: &super::Cfg, path: &str) -> Result<String, String> {
    net::http(&c.srv, &format!("{path}&dev={}", c.dev)).map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn fetch_info(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let ryd = if RYD.load(std::sync::atomic::Ordering::Relaxed) { "&ryd=1" } else { "" };
        let Ok(s) = q(&c, &format!("/v1/video?id={id}{ryd}")) else { return };
        let mut v = VInfo { id: id.clone(), ..Default::default() };
        for l in s.lines() {
            let (k, x) = l.split_at(l.len().min(2));
            match k.trim() {
                "c" => v.ch = x.into(),
                "n" => v.ch_name = x.into(),
                "s" => v.subs = x.parse().unwrap_or(0),
                "S" => v.subbed = x == "1",
                "O" => v.own = x == "1",
                "v" => v.views = x.parse().unwrap_or(0),
                "l" => v.likes = x.parse().unwrap_or(0),
                "x" => v.dislikes = x.parse().ok(),
                "r" => v.rating = x.into(),
                "p" => v.ts = x.parse().unwrap_or(0),
                "D" => v.desc.push(x.into()),
                "H" => v.heat = x.split(',').filter_map(|s| s.trim().parse().ok()).collect(),
                "C" => {
                    // début_ms TAB titre TAB miniature
                    let f: Vec<&str> = x.split('\t').collect();
                    if let (Some(Ok(t)), Some(n)) = (f.first().map(|t| t.parse::<i64>()), f.get(1)) {
                        v.chaps.push((t, n.chars().take(80).collect()));
                        v.chap_th.push(f.get(2).unwrap_or(&"").to_string());
                    }
                }
                "m" => v.comments = x.parse().unwrap_or(0),
                "t" => v.title = x.into(),
                "h" => v.handle = x.into(),
                "k" => v.cat = x.into(),
                _ => {}
            }
        }
        send(Ev::Info(v));
    });
}

pub fn fetch_avatar(c: &super::Cfg, ch: &str) {
    let (c, ch) = (c.clone(), ch.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http_img(&c.srv, &format!("/v1/avatar?ch={ch}&dev={}", c.dev)) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(ch, i.width as i32, i.height as i32, px));
    });
}

/// Avatar d'un auteur de commentaire (adresse yt3.ggpht.com), clé = l'adresse.
pub fn fetch_img(c: &super::Cfg, u: &str) {
    let (c, u) = (c.clone(), u.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http_img(&c.srv, &format!("/v1/img?u={u}")) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(u, i.width as i32, i.height as i32, px));
    });
}

/// Date façon appli TV : (« 16 nov. », « 2026 »).
fn day_month(ts: i64) -> (String, String) {
    // jours depuis 1970 -> date civile (algorithme de H. Hinnant)
    let z = ts.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    const M: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    (format!("{d} {}", M[(m - 1) as usize]), y.to_string())
}

/// 280040 -> « 280 040 »
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(' ');
        }
        o.push(ch);
    }
    o
}

/// Découpe un texte en lignes de largeur `w` (au plus `max` lignes, la dernière garde le reste).
fn wrap(gl: &mut Gl, s: &str, px: u16, f: u8, w: f32, max: usize) -> Vec<String> {
    // largeur cumulée mot par mot (chaque mot mesuré une seule fois) ; la dernière ligne s'arrête
    // dès qu'elle déborde (le texte la termine par « … »)
    let sp = gl.measure(" ", px, f);
    let mut out: Vec<String> = Vec::new();
    let (mut line, mut lw) = (String::new(), 0.0f32);
    for word in s.split_whitespace() {
        let ww = gl.measure(word, px, f);
        let nw = if line.is_empty() { ww } else { lw + sp + ww };
        if !line.is_empty() && nw > w {
            if out.len() + 1 < max {
                out.push(std::mem::take(&mut line));
                line = word.to_owned();
                lw = ww;
                continue;
            }
            // titres (gras) : coupés au dernier mot entier, sans « … » (appli TV)
            if f != 2 {
                line.push(' ');
                line.push_str(word);
            }
            break;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        lw = nw;
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

/// Entrée de la liste des abonnements : 0 Tous, 1 chaîne, 2 intertitre (« A-Z »).
#[derive(Clone, Default)]
pub struct SubEntry {
    pub kind: u8,
    pub tok: String,
    pub title: String,
    pub thumb: String,
    pub new: bool,
}

#[derive(Clone, Default)]
pub struct SubsPage {
    pub list: Vec<SubEntry>,
    pub all: Vec<Row>,
}

/// Rangées « r TAB titre » + cartes « h … TAB short ».
pub fn parse_rows(s: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for l in s.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        match f.first() {
            Some(&"r") => rows.push(Row { title: f.get(1).unwrap_or(&"").to_string(), items: vec![] }),
            Some(&"h") if f.len() >= 8 => {
                if let Some(r) = rows.last_mut() {
                    r.items.push(Item {
                        id: f[1].into(),
                        dur: f[2].into(),
                        live: f[3] == "1",
                        ch: f[4].into(),
                        meta: f[5].into(),
                        title: f[6].into(),
                        ts: 0,
                        short: f[7] == "1",
                        pct: f.get(8).and_then(|p| p.parse().ok()).unwrap_or(0),
                        th: f.get(9).unwrap_or(&"").to_string(),
                        start: f.get(10).and_then(|p| p.parse().ok()).unwrap_or(0),
                        badges: f.get(11).unwrap_or(&"").to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    rows.retain(|r| !r.items.is_empty());
    rows
}

/// Page de la Bibliothèque (pile : Bibliothèque > Historique, playlist…).
#[derive(Clone, Default)]
pub struct LPage {
    pub b: String,
    pub title: String,
    pub rows: Vec<Row>,
    pub loading: bool,
    pub r: usize,
    pub cols: Vec<usize>,
    /// jeton des jours suivants (historique) ; demande en cours
    pub more: String,
    pub busy: bool,
    /// onglet de chaîne : boutons de tri (titre, params, choisi)
    pub chips: Vec<(String, String, bool)>,
    /// carte d'où la page a été ouverte (playlist : sa miniature, celle de la 1re vidéo, sert de fond tout de suite)
    pub pre: Option<Item>,
    /// suite de chaque rangée (titre → jeton) et demandes en cours : défilement sans fin vers la droite
    pub rmore: HashMap<String, String>,
    pub rbusy: HashSet<String>,
}

/// Jetons de suite des rangées d'une page (« S » après les cartes d'une rangée « r »).
fn parse_row_toks(s: &str) -> HashMap<String, String> {
    let mut title = "";
    let mut m = HashMap::new();
    for l in s.lines() {
        if let Some(t) = l.strip_prefix("r\t") {
            title = t;
        } else if let Some(c) = l.strip_prefix("S\t") {
            m.insert(title.to_owned(), c.to_owned());
        }
    }
    m
}

/// Suite d'une rangée d'une rubrique (En direct, Jeux vidéo…) : cartes ajoutées au bout, jeton suivant.
pub fn fetch_page_row_more(c: &super::Cfg, b: &str, title: &str, tok: &str) {
    let (c, b, title, tok) = (c.clone(), b.to_owned(), title.to_owned(), tok.to_owned());
    thread::spawn(move || {
        let s = q(&c, &format!("/v1/rowmore?f=p&c={}", enc(&tok))).unwrap_or_default();
        let items: Vec<Item> = parse_rows(&s).into_iter().flat_map(|r| r.items).collect();
        let next = s.lines().find_map(|l| l.strip_prefix("S\t")).unwrap_or("").to_owned();
        send(Ev::PageRowMore(b, title, items, next));
    });
}

/// Icône d'une rangée (« \u{5}adresse\u{5}titre », chaîne ou jeu) : (adresse, reste du titre).
pub(super) fn row_icon(t: &str) -> (Option<&str>, &str) {
    match t.strip_prefix('\u{5}').and_then(|r| r.split_once('\u{5}')) {
        Some((u, rest)) => (Some(u), rest),
        None => (None, t),
    }
}

/// Rangée avec sous-titre (titre « \u{2} » sous-titre) : ses cartes descendent de 21 px (appli TV).
pub(super) fn sub_dy(r: &Row) -> f32 {
    if r.title.contains('\u{2}') && !r.title.starts_with('\u{6}') {
        12.0
    } else {
        0.0
    }
}

/// Gris d'un squelette de chargement (pulse doucement tant que l'écran se redessine) : jamais de « Chargement… ».
pub(super) fn skel_c() -> Rgba {
    let t = (super::now_ms() % 1_400_000) as f32 / 1000.0;
    let k = 0.5 + 0.5 * (t * std::f32::consts::TAU / 1.4).sin();
    let g = 0.13 + 0.045 * k;
    [g, g, g, 1.0]
}

/// Suite d'une rangée de l'accueil (défilement vers la droite, sans que ça se voie).
pub fn fetch_row_more(c: &super::Cfg, title: &str, tok: &str) {
    let (c, title, tok) = (c.clone(), title.to_owned(), tok.to_owned());
    thread::spawn(move || {
        let r = q(&c, &format!("/v1/rowmore?c={}", enc(&tok)));
        let s = r.unwrap_or_default();
        let items: Vec<Item> = super::parse_home(&format!("s\t{title}\n{s}")).into_iter().flat_map(|r| r.items).collect();
        let next: Vec<(String, String)> = s.lines().filter_map(|l| l.strip_prefix("S\t")).map(|t| (title.clone(), t.to_owned())).collect();
        send(Ev::HomeMore(next, Some((title, items))));
    });
}

pub fn fetch_shorts(c: &super::Cfg, cont: Option<String>) {
    let c = c.clone();
    thread::spawn(move || {
        let append = cont.is_some();
        let p = cont.map(|t| format!("/v1/shorts?c={}", enc(&t))).unwrap_or_else(|| "/v1/shorts?x=1".into());
        match q(&c, &p) {
            Ok(s) => {
                let ids = s.lines().filter_map(|l| l.strip_prefix("v ")).map(str::to_owned).collect();
                let cont = s.lines().find_map(|l| l.strip_prefix("c ")).map(str::to_owned);
                send(Ev::Shorts(ids, cont, append));
            }
            Err(e) => send(Ev::Err(format!("Shorts : {e}"))),
        }
    });
}

/// Page de l'appli TV ; l'historique vient du site web quand la session web est reliée (`ck`) : une rangée par jour.
/// Filtre de l'historique choisi (bouton « Tout » : 0 Tout, 1 Musique, 2 Shorts, 3 Podcasts, 4 Vidéos).
/// Écran vide d'une page : (icône, titre, explication).
pub fn empty_text(b: &str) -> (u32, &'static str, &'static str) {
    if b == "FEhistory" {
        if HIST_F.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            return (ic::TUNE, "Aucune vidéo avec ce filtre", "Choisissez un autre filtre avec le bouton en haut à droite pour retrouver vos vidéos.");
        }
        return (ic::HISTORY, "Votre historique est vide", "Les vidéos que vous regardez apparaîtront ici, pour les retrouver facilement.");
    }
    if b.starts_with("FEmy_youtube~cAc") {
        return (ic::WATCH_LATER, "Rien à regarder plus tard", "Gardez une vidéo pour plus tard depuis son menu : elle vous attendra ici.");
    }
    if b == "FEplaylist_aggregation" {
        return (ic::PLAYLIST_PLAY, "Aucune playlist pour l'instant", "Créez une playlist ou enregistrez celles qui vous plaisent : elles seront toutes réunies ici.");
    }
    if b.contains("~Podcasts") {
        return (ic::PODCASTS, "Aucun podcast pour l'instant", "Enregistrez des podcasts ou des épisodes : ils vous attendront ici.");
    }
    if b.contains("~Musique") {
        return (ic::MUSIC_NOTE, "Aucune musique pour l'instant", "Les titres et playlists musicales que vous enregistrez apparaîtront ici.");
    }
    if b.contains("~Vos%20vid") {
        return (ic::SMART_DISPLAY, "Aucune vidéo publiée", "Les vidéos que vous mettez en ligne sur votre chaîne apparaîtront ici.");
    }
    if b.starts_with("FEtopics_") {
        return (ic::EXPLORE, "Rien à découvrir pour le moment", "Revenez un peu plus tard : de nouvelles vidéos arrivent sans cesse.");
    }
    (ic::VIDEO_LIBRARY, "Il n'y a rien ici pour l'instant", "Cette page se remplira au fil de vos vidéos.")
}

pub static HIST_F: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub const HIST_FNAMES: [&str; 5] = ["Tout", "Musique", "Shorts", "Podcasts", "Vidéos"];

/// Bouton de l'historique (« pause », « resume », « clear ») puis état à jour et historique rechargé.
pub fn hist_ctl(c: &super::Cfg, ck: String, a: &'static str) {
    let c = c.clone();
    thread::spawn(move || {
        let r = net::http_post(&c.srv, &format!("/v1/history/ctl?dev={}&a={a}", c.dev), &ck);
        match r {
            Ok(_) => send(Ev::Msg(
                match a {
                    "pause" => "L'historique des vidéos regardées a été désactivé sur tous les appareils",
                    "resume" => "L'historique des vidéos regardées a été activé",
                    _ => "L'historique des vidéos regardées a été supprimé dans son intégralité",
                }
                .into(),
            )),
            Err(e) => send(Ev::Err(format!("Historique : {e}"))),
        }
        if let Ok(s) = net::http_post(&c.srv, &format!("/v1/history/ctl?dev={}&a=state", c.dev), &ck) {
            send(Ev::HistState(s.trim() == "p 1"));
        }
        fetch_page(&c, "FEhistory", Some(ck));
    });
}

pub fn fetch_page(c: &super::Cfg, b: &str, ck: Option<String>) {
    let (c, b) = (c.clone(), b.to_owned());
    thread::spawn(move || {
        if let Some(ck) = ck.filter(|_| b == "FEhistory") {
            // état « suspendu » du bouton, en parallèle
            let (c2, ck2) = (c.clone(), ck.clone());
            thread::spawn(move || {
                if let Ok(s) = net::http_post(&c2.srv, &format!("/v1/history/ctl?dev={}&a=state", c2.dev), &ck2) {
                    send(Ev::HistState(s.trim() == "p 1"));
                }
            });
            let f = HIST_F.load(std::sync::atomic::Ordering::Relaxed);
            match net::http_post(&c.srv, &format!("/v1/history/page?dev={}&f={f}", c.dev), &ck) {
                Ok(s) => {
                    let more = s.lines().find_map(|l| l.strip_prefix("C ")).unwrap_or("").to_owned();
                    send(Ev::Page(b, "Historique".into(), parse_rows(&s), more));
                    return;
                }
                Err(e) => crate::l!("historique par jour : {e}"),
            }
        }
        let seed = MIX_SEED.lock().unwrap().clone().filter(|x| x.0 == b).map_or(String::new(), |x| format!("&s={}", x.1));
        match q(&c, &format!("/v1/browse?b={b}{seed}")) {
            Ok(s) => {
                let title = s.lines().find_map(|l| l.strip_prefix("T ")).unwrap_or("").to_owned();
                let by = s.lines().find_map(|l| l.strip_prefix("B ")).unwrap_or("").to_owned();
                // longue playlist : la suite se charge en descendant (« C »)
                let more = s.lines().find_map(|l| l.strip_prefix("C ")).unwrap_or("").to_owned();
                // boutons de tri : 3e partie du titre (« titre \u{4} params \u{4} choisi », séparés par \u{3})
                let chips: Vec<String> = s.lines().filter_map(|l| l.strip_prefix("K ")).map(|l| l.replace('\t', "\u{4}")).collect();
                send(Ev::PageToks(b.clone(), parse_row_toks(&s)));
                // playlist : description en 3e partie (bouton « i » de sa page) ; ailleurs, les boutons de tri
                let third = if b.starts_with("VL") { s.lines().find_map(|l| l.strip_prefix("D ")).unwrap_or("").to_owned() } else { chips.join("\u{3}") };
                send(Ev::Page(b, format!("{title}\u{1}{by}\u{1}{third}"), parse_rows(&s), more));
            }
            Err(e) => send(Ev::Err(format!("Bibliothèque : {e}"))),
        }
    });
}

/// Suite d'une longue playlist (ou grille) de l'appli TV.
pub fn fetch_page_more(c: &super::Cfg, b: &str, tok: &str) {
    let (c, b, tok) = (c.clone(), b.to_owned(), tok.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/browse?b={b}&c={}", enc(&tok))) {
        Ok(s) => {
            let more = s.lines().find_map(|l| l.strip_prefix("C ")).unwrap_or("").to_owned();
            send(Ev::PageMore(b, parse_rows(&s), more));
        }
        Err(e) => {
            crate::l!("page {b}, suite : {e}");
            send(Ev::PageMore(b, vec![], String::new()));
        }
    });
}

/// Jours suivants de l'historique (défilement vers le bas).
pub fn fetch_hist_more(c: &super::Cfg, ck: String, tok: String) {
    let c = c.clone();
    let f = HIST_F.load(std::sync::atomic::Ordering::Relaxed);
    thread::spawn(move || match net::http_post(&c.srv, &format!("/v1/history/page?dev={}&f={f}&c={}", c.dev, enc(&tok)), &ck) {
        Ok(s) => {
            let more = s.lines().find_map(|l| l.strip_prefix("C ")).unwrap_or("").to_owned();
            send(Ev::PageMore("FEhistory".into(), parse_rows(&s), more));
        }
        Err(e) => {
            crate::l!("historique, suite : {e}");
            send(Ev::PageMore("FEhistory".into(), vec![], String::new()));
        }
    });
}

/// Recherche dans l'historique (résultats rangés par jour).
pub fn fetch_hsearch(c: &super::Cfg, ck: String, q: &str) {
    let (c, q) = (c.clone(), q.to_owned());
    thread::spawn(move || match net::http_post(&c.srv, &format!("/v1/history/page?dev={}&q={}", c.dev, enc(&q)), &ck) {
        Ok(s) => {
            send(Ev::SearchCont(q.clone(), s.lines().find_map(|l| l.strip_prefix("C ")).unwrap_or("").to_owned()));
            send(Ev::Search(q, parse_rows(&s)));
        }
        Err(e) => send(Ev::Err(format!("Recherche dans l'historique : {e}"))),
    });
}

/// Résultats suivants d'une recherche dans l'historique (en descendant dans les résultats).
pub fn fetch_hsearch_more(c: &super::Cfg, ck: String, q: &str, tok: &str) {
    let (c, q, tok) = (c.clone(), q.to_owned(), tok.to_owned());
    thread::spawn(move || match net::http_post(&c.srv, &format!("/v1/history/page?dev={}&c={}", c.dev, enc(&tok)), &ck) {
        Ok(s) => {
            let more = s.lines().find_map(|l| l.strip_prefix("C ")).unwrap_or("").to_owned();
            send(Ev::SearchMore(q, parse_rows(&s), more));
        }
        Err(e) => {
            crate::l!("recherche dans l'historique, suite : {e}");
            send(Ev::SearchMore(q, vec![], String::new()));
        }
    });
}

pub fn parse_subs_page(s: &str) -> SubsPage {
    let mut p = SubsPage { all: parse_rows(s), ..Default::default() };
    for l in s.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 6 && f[0] == "c" {
            let kind = match f[1] {
                "all" => 0,
                "ch" => 1,
                _ => 2,
            };
            p.list.push(SubEntry { kind, tok: f[2].into(), title: f[3].into(), thumb: f[4].into(), new: f[5] == "1" });
        }
    }
    p
}

pub fn fetch_subtab(c: &super::Cfg, tok: &str) {
    let (c, tok) = (c.clone(), tok.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/subtab?c={tok}")) {
        Ok(s) => {
            let hd = s.lines().find_map(|l| l.strip_prefix("H\t")).and_then(|l| l.split_once('\t')).map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap_or_default();
            send(Ev::SubTab(tok, parse_rows(&s), hd))
        }
        Err(e) => send(Ev::Err(format!("Abonnements : {e}"))),
    });
}

/// Petit avatar de la liste des abonnements (88×88).
/// Vignette 16:9 d'une playlist (142×80), rangée avec les avatars (clé : son adresse).
pub fn fetch_pl_thumb(c: &super::Cfg, u: &str) {
    let (c, u) = (c.clone(), u.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http_img(&c.srv, &format!("/v1/img?u={}&w=142&h=80", enc(&u))) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(u, i.width as i32, i.height as i32, px));
    });
}

pub fn fetch_small_img(c: &super::Cfg, u: &str) {
    let (c, u) = (c.clone(), u.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http_img(&c.srv, &format!("/v1/img?u={u}&w=88&h=88")) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(u, i.width as i32, i.height as i32, px));
    });
}

/// Liste des abonnements (appli TV) : « Tous » à y=231, entrées tous les 78,5 px, intertitre « A-Z » +60.
const SL_Y0: f32 = 231.0;
const SL_STEP: f32 = 78.5;
const SL_HDR: f32 = 60.5;
fn sl_y(list: &[SubEntry], i: usize) -> f32 {
    let mut y = SL_Y0;
    for e in &list[..i.min(list.len())] {
        y += SL_STEP + if e.kind == 2 { SL_HDR - SL_STEP + 0.0 } else { 0.0 };
    }
    y
}

/// Paramètre d'URL encodé (UTF-8, %XX).
/// Libellé d'un onglet de chaîne « UC…~tri~libellé » (encodé en %XX par le serveur), décodé.
fn tab_label(b: &str) -> String {
    let s = b.splitn(3, '~').nth(2).unwrap_or("").as_bytes();
    let mut o = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'%' && i + 2 < s.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&s[i + 1..i + 3]).unwrap_or(""), 16) {
                o.push(v);
                i += 3;
                continue;
            }
        }
        o.push(if s[i] == b'+' { b' ' } else { s[i] });
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn fetch_cc_list(c: &super::Cfg, id: &str) {
    cc_list_req(c, id, false);
}

/// Liste des sous-titres redemandée à l'ouverture du menu (sans choix automatique de piste) : la piste « Français
/// (traduit) » apparaît ou disparaît selon que le serveur joint ou non son service de traduction.
pub fn refresh_cc_list(c: &super::Cfg, id: &str) {
    cc_list_req(c, id, true);
}

fn cc_list_req(c: &super::Cfg, id: &str, refresh: bool) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(s) = net::http(&c.srv, &format!("/v1/cc?id={id}")).map(|b| String::from_utf8_lossy(&b).into_owned()) else { return };
        let tr = s
            .lines()
            .filter_map(|l| l.strip_prefix("t "))
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                Some((f.first()?.parse().ok()?, f.get(1)?.to_string(), f.get(2)?.to_string(), f.get(3) == Some(&"1")))
            })
            .collect();
        send(if refresh { Ev::CcRefresh(id, tr) } else { Ev::CcList(id, tr) });
    });
}

pub fn fetch_cc(c: &super::Cfg, id: &str, i: usize) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || match net::http(&c.srv, &format!("/v1/cc?id={id}&i={i}")).map(|b| String::from_utf8_lossy(&b).into_owned()) {
        Ok(s) => {
            let cues = s
                .lines()
                .filter_map(|l| l.strip_prefix("c "))
                .filter_map(|l| {
                    let mut f = l.splitn(3, '\t');
                    Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?.to_string()))
                })
                .collect();
            send(Ev::CcText(id, i, cues));
        }
        Err(e) => send(Ev::Err(format!("Sous-titres : {e}"))),
    });
}

/// Menu d'options d'une vidéo : entrées du serveur (indice, genre, libellé, chaîne), puis choix de playlist.
pub struct MenuSt {
    pub id: String,
    /// chaîne de la carte (« Bloquer la chaîne » : liste noire)
    pub ch: String,
    pub title: String,
    pub sub: String,
    pub items: Vec<(usize, String, String, String)>,
    pub pls: Vec<(String, String, bool)>,
    /// 0 options, 1 playlists, 2 confirmation (« Ne pas recommander la chaîne »)
    pub mode: u8,
    pub sel: usize,
    pub loading: bool,
    /// Short : miniature verticale centrée, titre et chaîne centrés (comme l'appli TV)
    pub short: bool,
}

/// Planches de miniatures : largeur, hauteur, nombre, colonnes, lignes, intervalle (ms), adresse ($N = planche).
#[derive(Clone)]
pub struct Sb {
    pub w: f32,
    pub h: f32,
    pub n: usize,
    pub cols: usize,
    pub rows: usize,
    pub every: i64,
    pub url: String,
    /// direct : image n° = numéro du segment (planche = segment / (colonnes × lignes))
    pub live: bool,
}

pub fn fetch_menu(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(s) = q(&c, &format!("/v1/menu?id={id}")) else { return };
        let head = s.lines().find_map(|l| l.strip_prefix("H ")).map(|h| (usize::MAX, "H".to_string(), h.to_string(), String::new()));
        let items = head
            .into_iter()
            .chain(s.lines().filter_map(|l| l.strip_prefix("m ")).filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                Some((f.first()?.parse().ok()?, f.get(1)?.to_string(), f.get(2)?.to_string(), f.get(3).unwrap_or(&"").to_string()))
            }))
            .collect();
        send(Ev::Menu(id, items));
    });
}

#[allow(dead_code)]
fn fetch_menu_old(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(s) = q(&c, &format!("/v1/menu?id={id}")) else { return };
        let items = s
            .lines()
            .filter_map(|l| l.strip_prefix("m "))
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                Some((f.first()?.parse().ok()?, f.get(1)?.to_string(), f.get(2)?.to_string(), f.get(3).unwrap_or(&"").to_string()))
            })
            .collect();
        send(Ev::Menu(id, items));
    });
}

pub fn fetch_pls(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/playlists?id={id}")) {
        Ok(s) => {
            let pls = s
                .lines()
                .filter_map(|l| l.strip_prefix("p "))
                .filter_map(|l| {
                    let f: Vec<&str> = l.split('\t').collect();
                    Some((f.first()?.to_string(), f.get(1)?.to_string(), f.get(2) == Some(&"1")))
                })
                .collect();
            let ths = s.lines().filter_map(|l| l.strip_prefix("p ")).map(|l| l.split('\t').nth(3).unwrap_or("").to_owned()).collect();
            send(Ev::Pls(id, pls, ths));
        }
        Err(e) => send(Ev::Msg(format!("Playlists : {e}"))),
    });
}

/// Action d'écriture sur le compte (avis, playlist) : message de YouTube ou erreur.
/// Avis « Pas intéressé » / « Ne pas recommander la chaîne » : refusé → la carte revient.
fn menu_fb(c: &super::Cfg, id: &str, i: usize) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/menu_do?id={id}&i={i}")) {
        Ok(s) => send(Ev::Msg(s.lines().find_map(|l| l.strip_prefix("ok ")).unwrap_or("C'est noté").to_owned())),
        Err(e) => {
            send(Ev::Unhide(id));
            send(Ev::Msg(format!("Action impossible : {e}")));
        }
    });
}

/// Annulation d'un avis (bouton « Annuler » de la carte masquée).
pub fn menu_undo(c: &super::Cfg, id: &str, i: usize) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/menu_undo?id={id}&i={i}")) {
        Ok(_) => send(Ev::Msg("Annulé".into())),
        Err(e) => send(Ev::Msg(format!("Annulation impossible : {e}"))),
    });
}

fn menu_act(c: &super::Cfg, path: String, ok: Option<String>) {
    let c = c.clone();
    thread::spawn(move || match q(&c, &path) {
        Ok(s) => send(Ev::Msg(ok.unwrap_or_else(|| s.lines().find_map(|l| l.strip_prefix("ok ")).unwrap_or("C'est fait").to_owned()))),
        Err(e) => send(Ev::Msg(format!("Action impossible : {e}"))),
    });
}

pub fn fetch_sb(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(s) = net::http(&c.srv, &format!("/v1/sb?id={id}")).map(|b| String::from_utf8_lossy(&b).into_owned()) else { return };
        let Some(f) = s.lines().find_map(|l| l.strip_prefix("s ")).map(|l| l.split(' ').map(str::to_owned).collect::<Vec<_>>()) else { return };
        let Some(url) = s.lines().find_map(|l| l.strip_prefix("u ")) else { return };
        let p = |i: usize| f.get(i).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
        if p(0) <= 0.0 || p(3) <= 0.0 || p(4) <= 0.0 || (p(2) <= 0.0 && !s.lines().any(|l| l == "l 1")) {
            return;
        }
        let live = s.lines().any(|l| l == "l 1");
        send(Ev::Sb(id, Sb { w: p(0) as f32, h: p(1) as f32, n: p(2) as usize, cols: p(3) as usize, rows: p(4) as usize, every: p(5) as i64, url: url.to_owned(), live }));
    });
}

/// Planche de miniatures (JPEG tel quel), rangée avec les avatars sous la clé « sb/vidéo/n ».
fn fetch_sheet(c: &super::Cfg, key: &str, url: &str) {
    let (c, key, url) = (c.clone(), key.to_owned(), url.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http_img(&c.srv, &format!("/v1/img?u={}", enc(&url))) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(key, i.width as i32, i.height as i32, px));
    });
}

/// Description absente (texte de l'appli TV).
const NO_DESC: &str = "Pas de description disponible pour cette vidéo";

/// Plus → Commentaires : avis sur l'appli, gardés par le serveur (data/feedback.txt) pour le développement.
const FEEDBACK: [&str; 5] = ["Problème de lecture", "Problème d'image", "Problème de son", "Problème d'affichage de l'appli", "Autre remarque"];

/// Notifications de la chaîne d'une vidéo (session web du compte, côté serveur).
fn fetch_notif(c: &super::Cfg, id: &str, ck: Option<String>) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let k = if id.len() == 24 && id.starts_with("UC") { "ch" } else { "id" };
        let Ok(s) = net::http_post(&c.srv, &format!("/v1/notif?{k}={id}&dev={}", c.dev), ck.as_deref().unwrap_or("")) else { return };
        let cur = s.lines().find_map(|l| l.strip_prefix("N ")).unwrap_or("").to_owned();
        let opts = s.lines().filter_map(|l| l.strip_prefix("o ")).filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_owned(), b.to_owned())).collect();
        send(Ev::Notif(id, cur, opts));
    });
}

/// Motifs de signalement (API YouTube), lus une fois.
/// Motifs pour signaler un commentaire (ceux du site, par la session web du compte).
fn fetch_creasons(c: &super::Cfg, vid: &str, cid: &str) {
    let (c, vid, cid) = (c.clone(), vid.to_owned(), cid.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/comment_report?id={vid}&c={}", enc(&cid))) {
        Ok(s) => {
            let v = s.lines().filter_map(|l| l.strip_prefix("r ")).filter_map(|l| l.split_once('\t')).map(|(k, t)| (k.to_owned(), t.to_owned(), vec![])).collect();
            send(Ev::Reasons(v));
        }
        Err(e) => send(Ev::Msg(format!("Signaler : {e}"))),
    });
}

fn fetch_reasons(c: &super::Cfg) {
    let c = c.clone();
    thread::spawn(move || match q(&c, "/v1/report/reasons?l=fr") {
        Ok(s) => {
            let mut v: Vec<(String, String, Vec<(String, String)>)> = Vec::new();
            for l in s.lines() {
                let f: Vec<&str> = l.get(2..).unwrap_or("").split('\t').collect();
                if l.starts_with("r ") && f.len() >= 2 {
                    v.push((f[0].to_owned(), f[1].to_owned(), vec![]));
                } else if l.starts_with("s ") && f.len() >= 3 {
                    if let Some(r) = v.iter_mut().find(|r| r.0 == f[0]) {
                        r.2.push((f[1].to_owned(), f[2].to_owned()));
                    }
                }
            }
            send(Ev::Reasons(v));
        }
        Err(e) => send(Ev::Msg(format!("Signaler : {e}"))),
    });
}

/// Qualités proposées (⚙ → Qualité) quand le serveur ne donne pas celles de la vidéo (0 = automatique).
const QUALS: [i32; 8] = [0, 2160, 1440, 1080, 720, 480, 360, 240];

/// Volume (⚙ → Audio, comme « Volume stable » chez YouTube) : (libellé, valeur du réglage « drc »).
const VOLS: [(&str, &str); 3] = [("Normalisé", "yt"), ("Volume stable", "1"), ("Sans normalisation", "0")];

/// Vitesses proposées (comme l'appli TV).
const SPEEDS: [f32; 8] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
/// Minuteur de mise en veille : (libellé, minutes ; -1 = fin de la vidéo, 0 = désactivé).
const SLEEPS: [(&str, i64); 8] = [("Désactivé", 0), ("À la fin de la vidéo", -1), ("15 min", 15), ("30 min", 30), ("45 min", 45), ("1 h", 60), ("1 h 30", 90), ("2 h", 120)];

pub fn fetch_skip(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http(&c.srv, &format!("/v1/skip?id={id}")) else { return };
        let s = String::from_utf8_lossy(&b);
        let mut v: Vec<(i64, i64, String)> = s
            .lines()
            .filter_map(|l| l.strip_prefix("g "))
            .filter_map(|l| {
                let f: Vec<&str> = l.split(' ').collect();
                Some((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?, f.get(2)?.to_string()))
            })
            .collect();
        // vidéo entièrement sponsorisée / en accès exclusif : « full:catégorie », retiré des passages à l'arrivée
        if let Some(f) = s.lines().find_map(|l| l.strip_prefix("F ")) {
            v.push((-1, -1, format!("full:{}", f.trim())));
        }
        send(Ev::Skip(id, v));
    });
}

/// Catégories SponsorBlock : (clé, libellé, couleur par défaut, comme l'extension).
/// Nouvelles vidéos (réglage du serveur « notify ») : demandées toutes les 10 min tant que ce profil est le
/// courant ; une vidéo n'est annoncée qu'une fois (déjà vues gardées dans notified.txt). Au tout premier passage,
/// rien n'est annoncé (les vidéos présentes sont seulement retenues).
pub fn new_vids_loop(c: &super::Cfg, bg: u64) {
    if c.dev.starts_with('g') {
        return;
    }
    let c = c.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(20));
        while super::BOOT_GEN.load(std::sync::atomic::Ordering::Relaxed) == bg {
            let f = format!("{}/notified.txt", c.files);
            let first = !std::path::Path::new(&f).exists();
            let mut seen: Vec<String> = std::fs::read_to_string(&f).unwrap_or_default().lines().map(str::to_owned).collect();
            let since = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64 - 600);
            if let Ok(s) = q(&c, &format!("/v1/new?since={since}")) {
                let v: Vec<(String, String)> = s
                    .lines()
                    .filter_map(|l| l.strip_prefix("n "))
                    .filter_map(|l| l.split_once('\t'))
                    .filter(|(id, _)| id.len() == 11 && !seen.iter().any(|x| x == id))
                    .map(|(a, b)| (a.to_owned(), b.to_owned()))
                    .collect();
                seen.extend(v.iter().map(|x| x.0.clone()));
                let keep = seen.len().saturating_sub(300);
                let _ = std::fs::write(&f, seen[keep..].join("\n"));
                if !first && !v.is_empty() {
                    crate::l!("nouvelles vidéos : {}", v.len());
                    send(Ev::NewVids(c.dev.clone(), v.into_iter().take(3).collect()));
                }
            }
            for _ in 0..60 {
                if super::BOOT_GEN.load(std::sync::atomic::Ordering::Relaxed) != bg {
                    return;
                }
                thread::sleep(Duration::from_secs(10));
            }
        }
    });
}

/// SponsorBlock : vérifie un groupe de vidéos (entièrement sponsorisées / autopromotion / accès exclusif).
pub fn fetch_sbfull(c: &super::Cfg, ids: Vec<String>) {
    let c = c.clone();
    thread::spawn(move || {
        for chunk in ids.chunks(60) {
            let Ok(b) = net::http(&c.srv, &format!("/v1/sbfull?ids={}", chunk.join(","))) else { continue };
            let s = String::from_utf8_lossy(&b);
            let found: std::collections::HashMap<&str, &str> = s.lines().filter_map(|l| l.strip_prefix("F ")).filter_map(|l| l.split_once(' ')).collect();
            send(Ev::SbFull(chunk.iter().map(|i| (i.clone(), found.get(i.as_str()).map(|c| c.trim().to_owned()))).collect()));
        }
    });
}

/// Chat du direct suivi (identifiant de la vidéo ; vide : arrêté).
static CHAT_ID: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Message du chat d'un direct : auteur, texte, montant (Super Chat), avatar, couleurs de l'en-tête et du corps
/// (Super Chat).
#[derive(Clone, Default)]
pub struct ChatMsg {
    pub a: String,
    pub t: String,
    pub paid: String,
    pub photo: String,
    pub hc: Rgba,
    pub bc: Rgba,
}

fn argb(s: &str) -> Rgba {
    let v = u32::from_str_radix(s.trim(), 16).unwrap_or(0xff1e88e5);
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0]
}

pub fn chat_stop() {
    CHAT_ID.lock().unwrap().clear();
}

/// Chat d'un direct : nouveaux messages demandés au serveur au rythme indiqué par YouTube, tant que ce direct
/// est le chat suivi.
pub fn chat_start(c: &super::Cfg, id: &str) {
    *CHAT_ID.lock().unwrap() = id.to_owned();
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let on = || *CHAT_ID.lock().unwrap() == id;
        let mut cont: Option<String> = None;
        let mut fails = 0;
        while on() {
            let p = format!("/v1/chat?id={id}{}", cont.as_deref().map(|x| format!("&c={}", enc(x))).unwrap_or_default());
            let mut wait = 5000;
            match q(&c, &p) {
                Ok(s) => {
                    fails = 0;
                    let mut v = Vec::new();
                    for l in s.lines() {
                        if let Some(x) = l.strip_prefix("c ") {
                            cont = Some(x.to_owned());
                        } else if let Some(x) = l.strip_prefix("w ") {
                            wait = x.trim().parse().unwrap_or(5000);
                        } else if let Some(x) = l.strip_prefix("m ") {
                            let f: Vec<&str> = x.split('\t').collect();
                            let g = |i: usize| f.get(i).unwrap_or(&"").to_string();
                            v.push(ChatMsg { a: g(0), t: g(1), photo: g(2), ..Default::default() });
                        } else if let Some(x) = l.strip_prefix("$ ") {
                            let f: Vec<&str> = x.split('\t').collect();
                            let g = |i: usize| f.get(i).unwrap_or(&"").to_string();
                            v.push(ChatMsg { a: g(0), paid: g(1), t: g(2), photo: g(3), hc: argb(&g(4)), bc: argb(&g(5)) });
                        }
                    }
                    if !v.is_empty() && on() {
                        send(Ev::Chat(id.clone(), v));
                    }
                }
                Err(e) => {
                    fails += 1;
                    crate::l!("chat {id} : {e}");
                    // pas de chat (direct sans chat, désactivé) : on s'arrête ; sinon nouvel essai plus tard
                    if cont.is_none() || fails >= 5 {
                        break;
                    }
                    wait = 10_000;
                }
            }
            let t0 = Instant::now();
            while on() && t0.elapsed() < Duration::from_millis(wait.clamp(1500, 20_000)) {
                thread::sleep(Duration::from_millis(250));
            }
        }
    });
}

/// Étiquette d'une vidéo entièrement sponsorisée / en accès exclusif (cartes : badge ajouté par le serveur).
pub const SB_FULL: [&str; 3] = ["Sponsorisée", "Autopromotion", "Accès exclusif"];

/// Vidéo entière : catégories (clé SponsorBlock, nom).
pub const SBV_CATS: [(&str, &str); 3] = [("sponsor", "Sponsor"), ("selfpromo", "Autopromo"), ("exclusive_access", "Accès exclusif")];
/// Rubriques où une vidéo entière peut être masquée (« * » : partout).
pub const SBV_PLACES: [(&str, &str); 13] = [
    ("*", "Partout"),
    ("home", "Accueil"),
    ("subs", "Abonnements"),
    ("chan", "Chaînes"),
    ("search", "Recherche"),
    ("sugg", "Suggestions du lecteur"),
    ("gaming", "Jeux vidéo"),
    ("music", "Musique"),
    ("live", "En direct"),
    ("news", "Actualités"),
    ("sports", "Sport"),
    ("podcasts", "Podcasts"),
    ("lib", "Bibliothèque et historique"),
];

/// Rubrique d'une page InnerTube (filtre « vidéo entière »).
/// Texte de la barre de recherche d'une rubrique ou d'une liste.
pub fn scope_label(s: &str) -> &'static str {
    match s {
        "gaming" => "Rechercher dans les jeux vidéo",
        "live" => "Rechercher un direct",
        "podcasts" => "Rechercher un podcast",
        "music" => "Rechercher de la musique",
        "news" => "Rechercher dans l'actualité",
        "sports" => "Rechercher dans le sport",
        "wl" => "Rechercher dans À regarder plus tard",
        "pl" => "Rechercher une playlist",
        "set" => "Rechercher dans les paramètres",
        "subs" => "Rechercher une chaîne",
        _ => "Rechercher",
    }
}

/// Recherche faite par l'API officielle (quota : pas de recherche pendant la saisie).
fn scope_api(s: &str) -> bool {
    matches!(s, "gaming" | "live" | "news" | "sports")
}

/// Recherche dans une liste de la TV (filtrée sur place, sans le serveur).
fn scope_local(s: &str) -> bool {
    matches!(s, "wl" | "pl" | "set" | "subs")
}

/// Nom d'une entrée des Paramètres.
fn set_title(e: &SetE) -> &'static str {
    match e {
        SetE::Choice { title, .. } | SetE::Info { title, .. } | SetE::Action { title, .. } | SetE::Look { title, .. } => title,
        SetE::Sponsor => "Passages",
        SetE::Sections => "Sections du menu",
        SetE::Admin => "Administration du serveur",
        SetE::Block => "Liste noire",
        SetE::SbFull => "Vidéo entière",
        SetE::Cat { name, .. } => name,
    }
}

/// Entrées des Paramètres qui contiennent tous les mots de `q` (nom d'abord, puis description), dans l'ordre.
fn set_find(q: &str) -> Vec<usize> {
    let w: Vec<String> = norm_q(q).split_whitespace().map(str::to_owned).collect();
    if w.is_empty() {
        return vec![];
    }
    let desc = |e: &SetE| match e {
        SetE::Choice { desc, .. } | SetE::Info { desc, .. } | SetE::Action { desc, .. } | SetE::Look { desc, .. } => *desc,
        SetE::Sponsor | SetE::SbFull => "SponsorBlock",
        _ => "",
    };
    let hit = |h: &str| w.iter().all(|x| norm_q(h).contains(x.as_str()));
    let all = || SETTINGS.iter().enumerate().filter(|e| !matches!(e.1, SetE::Cat { .. }));
    let mut v: Vec<usize> = all().filter(|e| hit(set_title(e.1))).map(|e| e.0).collect();
    let more: Vec<usize> = all().filter(|e| !v.contains(&e.0) && hit(&format!("{} {}", set_title(e.1), desc(e.1)))).map(|e| e.0).collect();
    v.extend(more);
    v
}

/// Minuscules sans accents ni ponctuation (filtre des listes).
fn norm_q(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect()
}

pub fn sbv_place(b: &str) -> &'static str {
    match b {
        "FEtopics_gaming" => "gaming",
        "FEtopics_podcasts" => "podcasts",
        "FEtopics_live" => "live",
        "FEtopics_music" => "music",
        "FEtopics_news" => "news",
        "FEtopics_sports" => "sports",
        _ if b.starts_with("UC") => "chan",
        _ => "lib",
    }
}

pub fn sb_full_label(cat: &str) -> &'static str {
    match cat {
        "exclusive_access" => SB_FULL[2],
        "selfpromo" => SB_FULL[1],
        _ => SB_FULL[0],
    }
}

pub const SB_CATS: [(&str, &str, Rgba); 9] = [
    ("sponsor", "Message sponsorisé", [0.0, 0.83, 0.0, 1.0]),
    ("selfpromo", "Autopromotion", [1.0, 1.0, 0.0, 1.0]),
    ("interaction", "Rappel d'abonnement", [0.8, 0.0, 1.0, 1.0]),
    ("intro", "Introduction", [0.0, 1.0, 1.0, 1.0]),
    ("outro", "Générique de fin", [0.01, 0.05, 0.93, 1.0]),
    ("preview", "Aperçu, récapitulatif", [0.0, 0.56, 0.84, 1.0]),
    ("music_offtopic", "Passage hors musique", [1.0, 0.6, 0.0, 1.0]),
    ("filler", "Remplissage, digression", [0.45, 0.0, 1.0, 1.0]),
    ("poi_highlight", "Moment fort", [1.0, 0.85, 0.2, 1.0]),
];
const SB_ACTS: [&str; 4] = ["Ne rien faire", "Couper le son", "Confirmer avec OK", "Passer automatiquement"];
/// Couleurs proposées (pastille de la catégorie) : d'abord celles de SponsorBlock par défaut (toutes, pour pouvoir
/// revenir à la couleur d'origine), puis quelques autres ; 7 × 2.
const SB_PALETTE: [Rgba; 14] = [
    [0.0, 0.83, 0.0, 1.0],
    [1.0, 1.0, 0.0, 1.0],
    [0.8, 0.0, 1.0, 1.0],
    [0.0, 1.0, 1.0, 1.0],
    [0.01, 0.05, 0.93, 1.0],
    [0.0, 0.56, 0.84, 1.0],
    [1.0, 0.6, 0.0, 1.0],
    [0.45, 0.0, 1.0, 1.0],
    [1.0, 0.85, 0.2, 1.0],
    [1.0, 0.0, 0.2, 1.0],
    [1.0, 0.4, 0.7, 1.0],
    [0.55, 0.35, 0.2, 1.0],
    [1.0, 1.0, 1.0, 1.0],
    [0.6, 0.6, 0.6, 1.0],
];

fn sb_label(cat: &str) -> &'static str {
    SB_CATS.iter().find(|c| c.0 == cat).map_or("Passage", |c| c.1)
}

fn skip_label(cat: &str) -> &'static str {
    match cat {
        "sponsor" => "Sponsor ignoré",
        "selfpromo" => "Autopromotion ignorée",
        "interaction" => "Rappel d'abonnement ignoré",
        "intro" => "Introduction ignorée",
        "outro" => "Générique de fin ignoré",
        "preview" => "Aperçu ignoré",
        _ => "Passage hors musique ignoré",
    }
}

pub fn fetch_suggest(c: &super::Cfg, q: &str) {
    let (c, q) = (c.clone(), q.to_owned());
    thread::spawn(move || {
        let Ok(s) = q2(&c, &format!("/v1/suggest?q={}", enc(&q))) else { return };
        send(Ev::Suggest(q, s.lines().filter_map(|l| l.strip_prefix("q ")).map(str::to_owned).collect()));
    });
}

pub fn fetch_search(c: &super::Cfg, q: &str, scope: &str) {
    let (c, q) = (c.clone(), q.to_owned());
    let sc = if scope.is_empty() { String::new() } else { format!("&in={scope}") };
    thread::spawn(move || match q2(&c, &format!("/v1/search?q={}{sc}", enc(&q))) {
        Ok(s) => send(Ev::Search(q, parse_rows(&s))),
        Err(e) => send(Ev::Err(format!("Recherche : {e}"))),
    });
}

/// Requête avec le dev de la TV (le chemin a déjà ses paramètres).
fn q2(c: &super::Cfg, path: &str) -> Result<String, String> {
    q(c, path)
}

/// Claviers de la recherche (4 rangées de 8, la 8e colonne : effacer / bascule / langue).
const KB: [[&str; 32]; 3] = [
    ["a", "b", "c", "d", "e", "f", "g", "⌫", "h", "i", "j", "k", "l", "m", "n", "&123", "o", "p", "q", "r", "s", "t", "u", "🌐", "v", "w", "x", "y", "z", "-", "'", ""],
    ["1", "2", "3", "4", "5", "6", "7", "⌫", "8", "9", "0", ".", ",", "?", "!", "ABC", "@", "#", "&", "(", ")", ":", "/", "🌐", "+", "=", "_", "\"", ";", "*", "%", ""],
    ["é", "è", "ê", "ë", "à", "â", "ä", "⌫", "ç", "ù", "û", "ü", "ô", "ö", "î", "ABC", "ï", "ÿ", "æ", "œ", "ñ", "ß", "’", "🌐", "É", "È", "À", "Ç", "-", "'", ".", ""],
];
const KB_BTN: [&str; 3] = ["ESPACE", "EFFACER", "RECHERCHER"];

// ---------- paramètres ----------

/// Réglages propres à chaque TV, jamais synchronisés (réseau, formats que la TV sait lire, cast, clavier).
const PREF_LOCAL: &[&str] = &["dns", "cast", "dial", "hdr", "codec", "quality", "kbd", "sync"];

/// Horodatage (serveur) des réglages synchronisés appliqués sur ce profil.
fn sync_ts(c: &super::Cfg) -> u64 {
    std::fs::read_to_string(format!("{}/sync_ts.txt", c.files)).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

fn parse_prefs(s: &str) -> (u64, Vec<(String, String)>) {
    let t = s.lines().find_map(|l| l.strip_prefix("t ")).and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    let v = s.lines().filter(|l| !l.starts_with("t ") && !l.starts_with("b ") && !l.starts_with("m ")).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())).collect();
    (t, v)
}

/// Réglages du compte sur le serveur : appliqués s'ils sont plus récents que ceux de cette TV. `push_none` : le
/// serveur n'en a pas encore (synchronisation tout juste activée), ceux de cette TV lui sont envoyés.
pub fn pull_prefs(c: &super::Cfg, push_none: bool) {
    if c.dev.starts_with('g') || load_prefs(&c.files).get("sync").is_some_and(|v| v == "0") {
        return;
    }
    let c = c.clone();
    thread::spawn(move || {
        let Ok(s) = q(&c, "/v1/prefs?x=1") else { return };
        let (t, v) = parse_prefs(&s);
        if t == 0 {
            if push_none {
                push_prefs(&c, &load_prefs(&c.files));
            }
            return;
        }
        if t > sync_ts(&c) {
            crate::l!("réglages : version {t} du serveur appliquée");
            send(Ev::Prefs(c.dev.clone(), v, t, None));
        }
    });
}

fn sync_body(p: &std::collections::HashMap<String, String>) -> String {
    let mut v: Vec<_> = p.iter().filter(|(k, _)| !PREF_LOCAL.contains(&k.as_str())).map(|(k, v)| format!("{k}={v}\n")).collect();
    v.sort();
    v.concat()
}

/// Réglages de ce compte envoyés au serveur (après un changement) : les autres TV du compte les reprendront.
fn push_prefs(c: &super::Cfg, p: &std::collections::HashMap<String, String>) {
    let (c, body) = (c.clone(), sync_body(p));
    thread::spawn(move || match net::http_post(&c.srv, &format!("/v1/prefs/put?dev={}", c.dev), &body) {
        Ok(s) => {
            let (t, _) = parse_prefs(&s);
            if t > 0 {
                let _ = std::fs::write(format!("{}/sync_ts.txt", c.files), t.to_string());
            }
        }
        Err(e) => crate::l!("réglages non envoyés au serveur : {e}"),
    });
}

/// Valeurs par défaut des réglages.
const PREF_DEF: &[(&str, &str)] = &[
    // réglages jamais touchés : valeur cochée par défaut
    ("cc_size", "0"),
    ("cc_color", "0"),
    ("cc_bg", "0"),
    ("cc_pos", "0"),
    ("audio_auto", "0"),
    ("saver", "0"),
    ("accent", "0"),
    ("density", "0"),
    ("card_text", "0"),
    ("thumb_q", "0"),
    ("launcher", "1"),
    ("sync", "1"),
    ("chat", "1"),
    ("chat_w", "m"),
    ("chat_bg", "half"),
    ("pv_delay", "1500"),
    ("seek_step", "10"),
    ("seek_chap", "1"),
    ("cc_auto", "mem"),
    ("drc", "yt"),
    ("c_dur", "1"),
    ("c_badge", "1"),
    ("topic_q", "all"),
    ("c_meta", "all"),
    ("next_cd", "8"),
    ("end_exit", "1"),
    ("clock", "0"),
    ("f_shorts", "0"),
    ("f_seen", "0"),
    ("f_live", "0"),
    ("f_min", "0"),
    ("hdr", "1"),
    ("autoplay", "1"),
    ("quality", "2160"),
    ("codec", "av01"),
    ("resume", "1"),
    ("sponsorblock", "basic"),
    ("okbtn", "ov"),
    ("vexit2", "0"),
    ("exit2", "0"),
    ("kbd", "def"),
    ("barcolor", "yt"),
    ("deco", "auto"),
    ("time_r", "total"),
    ("time_sb", "0"),
    ("preview", "1"),
    ("pv_sound", "1"),
    ("hist", "1"),
    ("ryd", "1"),
    ("cast", "1"),
    ("dial", "1"),
    ("dearrow_t", "0"),
    ("dearrow_i", "0"),
    ("dns", "sys"),
    ("sections", "search,home,shorts,subs,lib,history,gaming,podcasts,live,music,news,sports"),
    ("start", "home"),
];

/// Aperçu vidéo d'une carte (lecture muette à la place de la miniature).
pub struct Prev {
    pub id: String,
    pub rect: (f32, f32, f32, f32),
    pub res: Option<net::Res>,
    pub started: bool,
    /// première image affichée : la miniature laisse place à la vidéo
    pub shown: bool,
    /// instant de la première image (barre de progression de l'aperçu), dernier redessin de la barre
    pub shown_at: Option<Instant>,
    pub drawn: Option<Instant>,
    /// position de lecture à la première image ; début du fondu de la miniature (la vidéo avance vraiment à l'écran)
    pub pos0: Option<i64>,
    pub fade_at: Option<Instant>,
}

/// État de la session web du compte (gardée et renouvelée par le serveur) : nom, aucune, ou expirée.
pub fn web_check(c: &super::Cfg) {
    let c = c.clone();
    thread::spawn(move || match q(&c, "/v1/history/check?x=1") {
        Ok(s) => send(Ev::WebState(s.lines().find_map(|l| l.strip_prefix("n ").map(str::to_owned)))),
        Err(e) if e.contains("aucune session") => send(Ev::WebState(None)),
        Err(e) => {
            crate::l!("historique : vérification : {e}");
            if e.contains("non connectée") || e.contains("expir") {
                send(Ev::WebExpired(e));
            }
        }
    });
}

/// Contenu d'un écran d'appairage (ajout du compte, liaison de la session web).
pub struct Pair<'a> {
    pub step: &'a str,
    pub title: &'a str,
    pub desc: &'a str,
    pub status: &'a str,
    pub foot: &'a str,
    pub qr: Option<&'a (usize, Vec<bool>)>,
    pub host: &'a str,
    pub code: &'a str,
    /// logo de Google au centre du QR code (étape 1, connexion Google) au lieu de celui de l'appli
    pub google: bool,
}

/// QR code d'une adresse (calculé par le serveur).
pub fn fetch_qr(c: &super::Cfg, text: &str) {
    let (c, t) = (c.clone(), text.to_owned());
    thread::spawn(move || {
        let Ok(s) = q(&c, &format!("/v1/qr?t={}", enc(&t))) else { return };
        let Some((n, bits)) = s.lines().find_map(|l| l.strip_prefix("q ")).and_then(|x| x.split_once(' ')).and_then(|(n, b)| Some((n.parse::<usize>().ok()?, b.to_owned()))) else { return };
        if bits.len() == n * n {
            send(Ev::LoginQr(n, bits.bytes().map(|b| b == b'1').collect()));
        }
    });
}

/// Nouveau code de connexion Google (écran d'ajout du compte, bouton « Générer un nouveau code »).
pub fn login_new(c: &super::Cfg) {
    let c = c.clone();
    thread::spawn(move || {
        let Ok(s) = q(&c, "/v1/login/start?n=1") else { return };
        let g = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_owned();
        send(Ev::Login(g("c "), g("u ")));
    });
}

/// Écran du code de verrouillage : créer, confirmer, saisir (choix du compte), saisir (retrait du verrou).
pub const PIN_CREATE: u8 = 0;
pub const PIN_CONFIRM: u8 = 1;
pub const PIN_UNLOCK: u8 = 2;
pub const PIN_DISABLE: u8 = 3;

#[derive(Clone)]
pub struct Pin {
    pub dev: String,
    pub mode: u8,
    /// code saisi la première fois (confirmation)
    pub first: String,
    pub dig: String,
    /// touche sélectionnée du pavé (0-8 : 1-9, 9 : 0, 10 : effacer)
    pub sel: usize,
    /// « Besoin d'aide ? » sélectionné, panneau d'aide ouvert
    pub left: bool,
    pub help: bool,
}

impl Pin {
    pub fn new(dev: &str, mode: u8) -> Pin {
        Pin { dev: dev.to_owned(), mode, first: String::new(), dig: String::new(), sel: 0, left: false, help: false }
    }
    fn push(&mut self, d: u8) {
        if self.dig.len() < 4 {
            self.dig.push((b'0' + d) as char);
        }
    }
}

/// Centre d'une touche du pavé (mesuré sur l'appli TV).
fn pin_key_pos(k: usize) -> (f32, f32) {
    const X: [f32; 3] = [1305.0, 1425.0, 1545.0];
    const Y: [f32; 4] = [388.0, 508.0, 628.0, 748.0];
    match k {
        9 => (X[0], Y[3]),
        10 => (1485.0, Y[3]),
        _ => (X[k % 3], Y[k / 3]),
    }
}

/// Fond du « Qui regarde ? » du démarrage (appli TV officielle).
pub const WHO_BG: &str = "https://www.gstatic.com/ytlr/img/who_tube_gradient_1280x720.jpg";

/// Notes de la dernière version publiée.
pub fn fetch_changelog(c: &super::Cfg) {
    let c = c.clone();
    thread::spawn(move || {
        // « version \u{1} notes » : les notes sont celles de la dernière version publiée
        if let Ok(b) = net::http(&c.srv, "/v1/app/changelog") {
            let ver = net::http(&c.srv, "/v1/app/version").ok().map(|v| String::from_utf8_lossy(&v).split_whitespace().nth(1).unwrap_or("").to_owned()).unwrap_or_default();
            send(Ev::Changelog(format!("{ver}\u{1}{}", String::from_utf8_lossy(&b))));
        }
    });
}

/// « Rechercher une mise à jour » : nouvelle version -> téléchargée puis signalée (Ev::Update), sinon message.
pub fn check_now(c: &super::Cfg) {
    let c = c.clone();
    thread::spawn(move || {
        let Ok(b) = net::http(&c.srv, "/v1/app/version") else {
            send(Ev::UpdChecked("Serveur injoignable : réessayez plus tard".into()));
            return;
        };
        let s = String::from_utf8_lossy(&b);
        let mut f = s.split_whitespace();
        let (Some(vc), name) = (f.next().and_then(|v| v.parse::<i64>().ok()), f.next().unwrap_or("").to_owned()) else {
            send(Ev::UpdChecked("Aucune version publiée sur le serveur".into()));
            return;
        };
        if vc <= crate::jv::ver() {
            send(Ev::UpdChecked("Ultimate Smart Tube est à jour".into()));
            return;
        }
        match net::http(&c.srv, "/v1/app/apk") {
            Ok(apk) if apk.len() > 100_000 && &apk[..2] == b"PK" => {
                let path = format!("{}/update.apk", c.files);
                if std::fs::write(&path, &apk).is_ok() {
                    send(Ev::Update(path, name));
                } else {
                    send(Ev::UpdChecked("Mise à jour : enregistrement impossible".into()));
                }
            }
            _ => send(Ev::UpdChecked("Mise à jour : téléchargement impossible".into())),
        }
    });
}

/// Fond de l'écran de liaison : celui de l'écran de connexion de l'appli TV officielle.
pub const LINK_BG: &str = "https://www.gstatic.com/ytlr/img/uni_tube_gradient_1280x720.jpg";

/// Code de liaison : la page du serveur (adresse) l'attend avec les cookies.
pub fn web_code(c: &super::Cfg) {
    let c = c.clone();
    thread::spawn(move || match q(&c, &format!("/v1/web/code?tv={}", enc(&crate::tv_name()))) {
        Ok(s) => {
            let f = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_owned();
            let i = f("i ");
            let u = if i.is_empty() { f("u ") } else { format!("{}\n{i}", f("u ")) };
            // « q côté 0101… » : QR code de la page avec le code déjà saisi
            let q = f("q ");
            if let Some((n, bits)) = q.split_once(' ').and_then(|(n, b)| Some((n.parse::<usize>().ok()?, b))) {
                if bits.len() == n * n {
                    send(Ev::WebQr(n, bits.bytes().map(|b| b == b'1').collect()));
                }
            }
            send(Ev::WebCode(Ok((u, f("c ")))));
        }
        Err(e) => send(Ev::WebCode(Err(e))),
    });
}

/// Code utilisé sur la page ? (lié : nom du compte ; expiré : nouveau code)
pub fn web_status(c: &super::Cfg, code: &str) {
    let (c, code) = (c.clone(), code.to_owned());
    thread::spawn(move || {
        let Ok(s) = q(&c, &format!("/v1/web/status?c={code}")) else { return };
        if s.contains("s ok") {
            send(Ev::WebName(Ok(s.lines().find_map(|l| l.strip_prefix("n ")).unwrap_or("").to_owned())));
        } else if s.contains("s gone") {
            web_code(&c);
        }
    });
}

/// Return YouTube Dislike activé (lu par le fil qui charge la fiche de la vidéo).
static RYD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn bar_rgba(v: &str) -> Rgba {
    match v {
        "red" => [1.0, 0.0, 0.2, 1.0],
        "green" => [0.15, 0.85, 0.35, 1.0],
        "blue" => [0.2, 0.55, 1.0, 1.0],
        "purple" => [0.62, 0.35, 1.0, 1.0],
        "pink" => [1.0, 0.35, 0.7, 1.0],
        "orange" => [1.0, 0.55, 0.1, 1.0],
        "yellow" => [1.0, 0.85, 0.1, 1.0],
        "cyan" => [0.1, 0.85, 0.95, 1.0],
        _ => WHITE,
    }
}

/// Choix recommandés d'après l'appareil (détectés au démarrage) : (format, définition maximale, HDR). Rien de
/// détecté : ceux de la TV de référence (AV1, 4K).
static HW: std::sync::Mutex<Option<(String, String, String)>> = std::sync::Mutex::new(None);

/// « codec=av01;h=2160;fps=60;hdr=0 » (appli Java).
pub fn set_hw(s: &str) {
    let g = |k: &str| s.split(';').find_map(|p| p.strip_prefix(k).and_then(|v| v.strip_prefix('='))).unwrap_or("").to_owned();
    let h = match g("h").parse::<u32>().unwrap_or(2160) {
        h if h >= 2160 => "2160",
        h if h >= 1440 => "1440",
        h if h >= 1080 => "1080",
        _ => "720",
    };
    *HW.lock().unwrap() = Some((g("codec"), h.to_owned(), g("hdr")));
}

/// Valeur recommandée d'un réglage (format vidéo, qualité maximale, HDR), si l'appareil a été examiné.
pub(super) fn rec_of(key: &str) -> Option<String> {
    let hw = HW.lock().unwrap();
    let (c, h, d) = hw.as_ref()?;
    match key {
        "codec" => Some(c.clone()),
        "quality" => Some(h.clone()),
        "hdr" => Some(d.clone()),
        _ => None,
    }
}

/// Libellé d'un choix des Paramètres, « (recommandé) » ajouté au choix conseillé pour cet appareil.
pub(super) fn opt_label(key: &str, l: &str, v: &str) -> std::borrow::Cow<'static, str> {
    match rec_of(key) {
        Some(r) if r == v => format!("{l} (recommandé)").into(),
        _ => l.to_owned().into(),
    }
}

/// Réglages par défaut : ceux du tableau, format et qualité d'après l'appareil (un réglage choisi l'emporte).
fn pref_defaults() -> std::collections::HashMap<String, String> {
    let mut m: std::collections::HashMap<String, String> = PREF_DEF.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    for k in ["codec", "quality"] {
        if let Some(v) = rec_of(k).filter(|v| !v.is_empty()) {
            m.insert(k.to_owned(), v);
        }
    }
    m
}

pub fn load_prefs(files: &str) -> std::collections::HashMap<String, String> {
    let mut m = pref_defaults();
    if let Ok(s) = std::fs::read_to_string(format!("{files}/settings.txt")) {
        for l in s.lines() {
            if let Some((k, v)) = l.split_once('=') {
                m.insert(k.trim().to_owned(), v.trim().to_owned());
            }
        }
    }
    net::set_dns(m.get("dns").map_or("sys", |s| s.as_str()));
    RYD.store(m.get("ryd").is_none_or(|v| v == "1"), std::sync::atomic::Ordering::Relaxed);
    crate::cast::set_flags(m.get("cast").is_none_or(|v| v == "1"), m.get("dial").is_none_or(|v| v == "1"));
    net::set_da((m.get("dearrow_t").is_some_and(|v| v == "1") as u8) | ((m.get("dearrow_i").is_some_and(|v| v == "1") as u8) << 1));
    m
}

/// Entrée de la page Paramètres : intertitre, choix (clé, options), information, action.
enum SetE {
    /// catégorie : nom, icône, résumé de ce qu'elle contient (les entrées qui suivent, jusqu'à la suivante)
    Cat { name: &'static str, icon: u32, desc: &'static str },
    Choice { key: &'static str, title: &'static str, desc: &'static str, icon: u32, opts: &'static [(&'static str, &'static str)] },
    Info { id: u8, title: &'static str, desc: &'static str, icon: u32 },
    Action { id: u8, title: &'static str, desc: &'static str, icon: u32, button: &'static str },
    /// ordre, affichage et section de départ du menu
    Sections,
    /// SponsorBlock : par catégorie, affichage sur la barre, action et couleur
    Sponsor,
    /// administration du serveur (réglages du serveur, réservés aux administrateurs définis sur le serveur)
    Admin,
    /// liste noire : chaînes et mots-clés masqués
    Block,
    /// SponsorBlock, vidéo entière : par catégorie, étiquette et rubriques où ces vidéos sont masquées
    SbFull,
    /// page de personnalisation (ui_look.rs) : 1 barre de lecture, 2 cadre des cartes, 3 boutons du lecteur
    Look { id: u8, title: &'static str, desc: &'static str, icon: u32 },
}

/// Minuscules sans accents (comparaisons de la liste noire).
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            'ñ' => 'n',
            '’' => '\'',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Ligne de la page d'administration du serveur.
pub enum ARow {
    Info(String, String),
    Choice { key: String, title: String, desc: String, cur: String, opts: Vec<(String, String)> },
    Act { id: String, title: String, desc: String, button: String, confirm: String },
}

/// Page d'administration du serveur : droits de ce compte sur cette TV, puis lignes données par le serveur.
#[derive(Default)]
pub struct Adm {
    /// 0 pas chargée, 1 en chargement, 2 chargée, 3 erreur
    pub st: u8,
    pub ok: bool,
    pub msg: String,
    pub rows: Vec<ARow>,
    /// ligne choisie, menu de choix ouvert (et choix visé), confirmation d'une action
    pub r: usize,
    pub pop: bool,
    pub ps: usize,
    pub conf: bool,
}

impl Adm {
    pub fn load(&mut self, r: Result<String, String>) {
        let s = match r {
            Ok(s) => s,
            Err(e) => {
                self.st = 3;
                self.msg = e;
                self.rows.clear();
                return;
            }
        };
        self.rows.clear();
        for l in s.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            match f[0] {
                x if x.starts_with("A ") => {
                    self.ok = x == "A 1";
                    self.msg = f.get(1).unwrap_or(&"").to_string();
                }
                "i" if f.len() >= 3 => self.rows.push(ARow::Info(f[1].into(), f[2].into())),
                "c" if f.len() >= 6 => self.rows.push(ARow::Choice {
                    key: f[1].into(),
                    title: f[2].into(),
                    desc: f[3].into(),
                    cur: f[4].into(),
                    opts: f[5].split('|').filter_map(|o| o.rsplit_once('=')).map(|(a, b)| (a.to_owned(), b.to_owned())).collect(),
                }),
                "a" if f.len() >= 5 => self.rows.push(ARow::Act { id: f[1].into(), title: f[2].into(), desc: f[3].into(), button: f[4].into(), confirm: f.get(5).unwrap_or(&"").to_string() }),
                _ => {}
            }
        }
        self.st = 2;
        self.r = self.r.min(self.rows.len().saturating_sub(1));
    }
}

/// Page d'administration demandée au serveur (droits vérifiés par lui).
pub fn fetch_admin(c: &super::Cfg) {
    let c = c.clone();
    thread::spawn(move || send(Ev::Admin(q(&c, "/v1/admin?x=1"))));
}

/// Réglage du serveur ou action d'administration, puis page rechargée.
fn admin_req(c: &super::Cfg, path: String, ok: &'static str) {
    let c = c.clone();
    thread::spawn(move || {
        match q(&c, &path) {
            Ok(s) => send(Ev::Msg(s.lines().find_map(|l| l.strip_prefix("m ")).map_or(ok.to_owned(), str::to_owned))),
            Err(e) => send(Ev::Msg(format!("Serveur : {e}"))),
        }
        send(Ev::Admin(q(&c, "/v1/admin?x=1")));
    });
}

/// Adresse du serveur en cours de modification : champ (clavier de la TV), « Tester », puis « Valider » (Paramètres)
/// ou « Suivant » (écran d'accueil), possible seulement une fois l'adresse testée et reconnue comme un serveur
/// Ultimate Agent Tube. Retour sans valider : l'ancienne adresse reste.
pub struct SrvEd {
    pub text: String,
    /// 0 à tester, 1 test en cours, 2 serveur reconnu, 3 échec
    pub st: u8,
    pub msg: String,
    /// 0 champ, 1 Tester, 2 Valider / Suivant / Demander l'accès (fenêtre du prénom : 0 champ, 1 Annuler, 2 Envoyer)
    pub foc: u8,
    pub onb: bool,
    /// serveur du réseau local (pas de demande d'accès) ; accès déjà accordé (clé gardée acceptée)
    pub local: bool,
    pub authed: bool,
    /// fenêtre « Demander l'accès » ouverte, prénom ou pseudo saisi, demande envoyée en attente de réponse
    pub ask: bool,
    pub name: String,
    pub waiting: bool,
}
impl SrvEd {
    pub fn new(text: &str, onb: bool) -> SrvEd {
        SrvEd { text: text.to_owned(), st: 0, msg: String::new(), foc: if onb { 1 } else { 0 }, onb, local: true, authed: false, ask: false, name: String::new(), waiting: false }
    }

    /// Serveur reconnu hors du réseau local, sans accès accordé : bouton « Demander l'accès ».
    pub fn need_access(&self) -> bool {
        !self.local && !self.authed
    }

    /// Texte modifié au clavier (adresse, ou prénom dans la fenêtre de demande) : adresse à tester de nouveau.
    pub fn edited(&mut self, t: &str) {
        if self.ask {
            self.name = t.chars().filter(|c| !c.is_control() && *c != '@').take(40).collect();
            return;
        }
        let t: String = t.chars().filter(|c| !c.is_whitespace()).take(200).collect();
        if t != self.text {
            self.text = t;
            self.st = 0;
            self.msg.clear();
            self.waiting = false;
            ACCESS_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn result(&mut self, r: Result<(String, bool, bool), String>) {
        match r {
            Ok((v, local, authed)) => {
                self.st = 2;
                (self.local, self.authed) = (local, authed);
                self.msg = if local {
                    format!("Ultimate Agent Tube {v} trouvé (réseau local)")
                } else if authed {
                    format!("Ultimate Agent Tube {v} : accès accordé")
                } else {
                    format!("Ultimate Agent Tube {v} trouvé : demandez l'accès")
                };
                self.foc = 2;
            }
            Err(e) => {
                self.st = 3;
                self.msg = e;
            }
        }
    }
}

/// Demande d'accès en cours (une seule) : un changement d'adresse ou une sortie de l'éditeur l'abandonne.
static ACCESS_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Modèle de la TV pour la demande d'accès : « tv-fabricant-modèle » (minuscules, tirets).
fn tv_model() -> String {
    let n = crate::tv_name();
    let m = n.split_once('|').map_or(n.as_str(), |x| x.1);
    let m: String = m.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let m = m.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
    format!("tv-{}", if m.is_empty() { "android" } else { &m })
}

/// Demande d'accès : nouvelle clé Ed25519, envoyée au serveur avec « prénom@modèle », puis état suivi toutes les
/// 4 s (15 min au plus) jusqu'à la réponse de l'administrateur ; acceptée : connexion avec la clé, gardée.
fn access_flow(t: String, who: String, g: u32) {
    use std::sync::atomic::Ordering::Relaxed;
    let alive = || ACCESS_GEN.load(Relaxed) == g;
    let (seed, public) = crate::key::generate();
    let msg = |s: &str, m: &str| send(Ev::SrvAccess(t.clone(), s.to_owned(), m.to_owned()));
    let st = match net::access_request(&t, &public, &who) {
        Ok(s) => s,
        Err(e) => return msg("error", &e),
    };
    let t0 = Instant::now();
    let mut st = st;
    loop {
        if !alive() {
            return;
        }
        match st.as_str() {
            "accepted" => {
                return match net::login_with(&t, &seed, &public) {
                    Ok(_) => {
                        net::set_key(Some((seed, public)));
                        let _ = net::login_with(&t, &seed, &public);
                        msg("accepted", "Accès accordé")
                    }
                    Err(e) => msg("error", &format!("Accès accordé, mais connexion impossible : {e}")),
                };
            }
            "refused" => return msg("refused", "L'administrateur a refusé l'accès"),
            "blocked" => return msg("blocked", "Demandes bloquées par l'administrateur"),
            "pending" => msg("pending", "Demande envoyée : en attente de l'administrateur du serveur"),
            _ => return msg("error", "Demande introuvable sur le serveur"),
        }
        if t0.elapsed() > Duration::from_secs(900) {
            return msg("error", "Pas de réponse de l'administrateur : réessayez plus tard");
        }
        std::thread::sleep(Duration::from_secs(4));
        st = net::access_status(&t, &public).unwrap_or_else(|_| "pending".into());
    }
}

/// Fond uni des écrans plein cadre.
const BGC0: Rgba = [0.059, 0.059, 0.059, 1.0];

/// Pastille rouge (mise à jour disponible, session web à lier).
pub const RED_DOT: Rgba = [1.0, 0.13, 0.13, 1.0];

/// Largeur des boutons de choix des Paramètres (les libellés longs, « Lecteur en permanence seulement », tiennent).
const PILL_W: f32 = 760.0;

/// Indices des catégories dans SETTINGS.
fn set_cats() -> Vec<usize> {
    SETTINGS.iter().enumerate().filter(|e| matches!(e.1, SetE::Cat { .. })).map(|e| e.0).collect()
}

/// Entrées d'une catégorie : de celle qui suit `c` jusqu'à la catégorie suivante (exclue).
fn cat_range(c: usize) -> (usize, usize) {
    let b = SETTINGS.iter().enumerate().skip(c + 1).find(|e| matches!(e.1, SetE::Cat { .. })).map_or(SETTINGS.len(), |e| e.0);
    (c + 1, b)
}

const SETTINGS: &[SetE] = &[
    SetE::Cat { name: "Lecture", icon: ic::SMART_DISPLAY, desc: "Enchaînement, reprise, qualité, HDR, son et sous-titres" },
    SetE::Choice { key: "autoplay", title: "Lecture automatique de la vidéo suivante", desc: "À la fin d'une vidéo, la vidéo suivante démarre automatiquement", icon: ic::PLAYLIST_PLAY, opts: &[("Activée", "1"), ("Désactivée", "0")] },
    SetE::Choice { key: "next_cd", title: "Compte à rebours de la vidéo suivante", desc: "La carte « À suivre » apparaît autant de secondes avant la fin ; à zéro, la vidéo suivante démarre", icon: ic::SKIP_NEXT, opts: &[("3 secondes", "3"), ("5 secondes", "5"), ("8 secondes", "8"), ("10 secondes", "10"), ("15 secondes", "15"), ("20 secondes", "20")] },
    SetE::Choice { key: "end_exit", title: "Fin de la vidéo sans vidéo suivante", desc: "Lecture automatique désactivée ou vidéo suivante refusée (✕, Retour) : revenir à l'écran précédent, ou rester sur la dernière image", icon: ic::EXIT_TO_APP, opts: &[("Revenir à l'écran précédent", "1"), ("Rester sur la dernière image", "0")] },
    SetE::Choice { key: "resume", title: "Reprise de la lecture", desc: "Reprendre une vidéo là où elle s'était arrêtée", icon: ic::HISTORY, opts: &[("Activée", "1"), ("Désactivée", "0")] },
    SetE::Choice { key: "quality", title: "Qualité maximale", desc: "La meilleure qualité disponible jusqu'à cette limite", icon: ic::HD, opts: &[("Automatique, 4K max", "2160"), ("1440p", "1440"), ("1080p", "1080"), ("720p", "720")] },
    SetE::Choice { key: "hdr", title: "HDR", desc: "Vidéos HDR en HDR (HDR10, HLG) : couleurs et luminosité étendues sur cette TV", icon: ic::HD, opts: &[("Activé", "1"), ("Désactivé", "0")] },
    SetE::Choice { key: "codec", title: "Format vidéo préféré", desc: "AV1 : meilleure image à débit égal. VP9 et H.264 : pour comparer ou dépanner", icon: ic::TUNE, opts: &[("AV1", "av01"), ("VP9", "vp9"), ("H.264", "avc1")] },
    SetE::Choice { key: "drc", title: "Volume des vidéos", desc: "Normalisé (comme YouTube) : les vidéos trop fortes sont baissées. Volume stable : les vidéos trop faibles sont aussi remontées (jusqu'à +4 dB). Sans normalisation : le son tel quel", icon: ic::TUNE, opts: &[("Normalisé", "yt"), ("Volume stable", "1"), ("Sans normalisation", "0")] },
    SetE::Choice { key: "chat", title: "Chat des directs", desc: "Chat affiché au départ d'un direct, à droite de la vidéo (commandes masquées) ; le bouton « Chat en direct » du lecteur l'affiche ou le masque", icon: ic::LIVE_TV, opts: &[("Affiché", "1"), ("Masqué", "0")] },
    SetE::Choice { key: "chat_w", title: "Taille du chat", desc: "Largeur de la colonne du chat et taille du texte", icon: ic::TUNE, opts: &[("Petite", "s"), ("Moyenne", "m"), ("Grande", "l")] },
    SetE::Choice { key: "chat_bg", title: "Fond du chat", desc: "Fond derrière les messages du chat (transparent : texte ombré directement sur la vidéo)", icon: ic::PALETTE, opts: &[("Sombre", "dark"), ("Translucide", "half"), ("Transparent", "none")] },
    SetE::Choice { key: "cc_size", title: "Taille des sous-titres", desc: "Texte des sous-titres pendant la lecture", icon: ic::SUBTITLES, opts: &[("Petite", "s"), ("Normale", "0"), ("Grande", "l"), ("Très grande", "xl")] },
    SetE::Choice { key: "cc_color", title: "Couleur des sous-titres", desc: "Couleur du texte", icon: ic::PALETTE, opts: &[("Blanc", "0"), ("Jaune", "yellow"), ("Cyan", "cyan"), ("Vert", "green")] },
    SetE::Choice { key: "cc_bg", title: "Fond des sous-titres", desc: "Sans fond : texte ombré directement sur la vidéo", icon: ic::SUBTITLES, opts: &[("Translucide", "0"), ("Noir", "full"), ("Aucun", "none")] },
    SetE::Choice { key: "cc_pos", title: "Position des sous-titres", desc: "Place des sous-titres à l'écran", icon: ic::SWAP_VERT, opts: &[("En bas", "0"), ("Plus haut", "mid"), ("En haut", "top")] },
    SetE::Choice { key: "cc_auto", title: "Sous-titres automatiques", desc: "Dernier choix : comme la vidéo précédente. Langue étrangère : sous-titres dans votre langue seulement quand la vidéo est dans une autre langue", icon: ic::SUBTITLES, opts: &[("Dernier choix", "mem"), ("Langue étrangère", "foreign"), ("Jamais", "never")] },
    SetE::Cat { name: "Télécommande et clavier", icon: ic::KEYBOARD, desc: "Touche OK, avance et recul, touche Retour, clavier de recherche" },
    SetE::Choice { key: "okbtn", title: "Touche OK pendant la lecture", desc: "Commandes masquées : OK les affiche, met en pause sans les afficher (une flèche les affiche), ou les deux", icon: ic::RADIO_BUTTON_CHECKED, opts: &[("Afficher les commandes", "ov"), ("Pause seulement", "pause"), ("Pause et commandes", "both")] },
    SetE::Choice { key: "seek_step", title: "Avance et recul", desc: "Durée parcourue à chaque appui sur la barre de lecture (touche maintenue : le pas grandit)", icon: ic::FORWARD_10, opts: &[("5 secondes", "5"), ("10 secondes", "10"), ("15 secondes", "15"), ("30 secondes", "30")] },
    SetE::Choice { key: "seek_chap", title: "Arrêt aux chapitres", desc: "En avançant ou en reculant, s'arrêter au début d'un chapitre quand on le croise", icon: ic::VIEW_LIST, opts: &[("Activé", "1"), ("Désactivé", "0")] },
    SetE::Choice { key: "vexit2", title: "Quitter une vidéo", desc: "Appuis sur Retour pour arrêter la vidéo (commandes masquées)", icon: ic::ARROW_BACK, opts: &[("Un appui", "0"), ("Deux appuis (confirmation)", "1")] },
    SetE::Choice { key: "exit2", title: "Quitter l'application", desc: "Appuis sur Retour pour fermer Ultimate Smart Tube", icon: ic::EXIT_TO_APP, opts: &[("Un appui", "0"), ("Deux appuis (confirmation)", "1")] },
    SetE::Choice { key: "kbd", title: "Clavier de recherche", desc: "Clavier de l'appli ; avec le clavier TV : Haut jusqu'à la barre, puis OK ; ou clavier TV seul, ouvert dès la recherche", icon: ic::SEARCH, opts: &[("Clavier par défaut", "def"), ("Clavier par défaut + clavier TV", "both"), ("Clavier TV uniquement", "tv")] },
    SetE::Choice { key: "topic_q", title: "Recherche dans les rubriques", desc: "Jeux vidéo, Actualités, Sport, Musique… : recherche dans tout YouTube, comme depuis l'accueil, ou limitée à la rubrique ouverte (utilise le quota de l'API officielle). Historique, abonnements, listes et paramètres cherchent toujours dans leur propre liste", icon: ic::SEARCH, opts: &[("Tout YouTube", "all"), ("Dans la rubrique", "topic")] },
    SetE::Cat { name: "Affichage", icon: ic::PALETTE, desc: "Menu, aperçu des vidéos, cartes, barre de lecture et horloge" },
    SetE::Sections,
    SetE::Choice { key: "preview", title: "Aperçu vidéo", desc: "La vidéo sélectionnée depuis un instant démarre à la place de sa miniature", icon: ic::PLAY_ARROW, opts: &[("Activé", "1"), ("Uniquement sur YouTube Music", "music"), ("Désactivé", "0")] },
    SetE::Choice { key: "audio_auto", title: "Mode audio seul automatique", desc: "Musiques et podcasts lancés directement en mode audio seul (bouton ♪ du lecteur pour revenir à la vidéo)", icon: ic::MUSIC_NOTE, opts: &[("Désactivé", "0"), ("Toutes les musiques", "m"), ("Tous les podcasts", "p"), ("Musiques et podcasts", "mp")] },
    SetE::Choice { key: "pv_sound", title: "Son de l'aperçu vidéo", desc: "L'aperçu d'une carte se lit avec le son, ou sans (ou seulement dans la rubrique Musique)", icon: ic::VOLUME_UP, opts: &[("Avec le son", "1"), ("Uniquement sur YouTube Music", "music"), ("Sans le son", "0")] },
    SetE::Choice { key: "pv_delay", title: "Délai de l'aperçu vidéo", desc: "Temps d'immobilité sur une carte avant que son aperçu démarre", icon: ic::SCHEDULE, opts: &[("1 seconde", "1000"), ("1,5 seconde", "1500"), ("3 secondes", "3000")] },
    SetE::Choice { key: "c_dur", title: "Durée sur les cartes", desc: "Durée de la vidéo en bas à droite de la miniature", icon: ic::SCHEDULE, opts: &[("Affichée", "1"), ("Masquée", "0")] },
    SetE::Choice { key: "c_badge", title: "Badges sur les cartes", desc: "Étiquettes sous le titre (4K, Nouveau, CC…)", icon: ic::HD, opts: &[("Affichés", "1"), ("Masqués", "0")] },
    SetE::Choice { key: "c_meta", title: "Vues et date sur les cartes", desc: "Ligne sous le nom de la chaîne", icon: ic::HISTORY, opts: &[("Vues et date", "all"), ("Vues seulement", "views"), ("Date seulement", "date"), ("Masquées", "none")] },
    SetE::Choice { key: "saver", title: "Économiseur d'écran", desc: "Sans rien toucher (hors lecture) : les vidéos recommandées défilent en grand ; une touche pour revenir", icon: ic::BEDTIME, opts: &[("Désactivé", "0"), ("Après 2 min", "2"), ("Après 5 min", "5"), ("Après 10 min", "10")] },
    SetE::Look { id: 2, title: "Cadre des cartes", desc: "Cadre de la vidéo sélectionnée : couleur unie, dégradé ou une couleur par côté", icon: ic::PALETTE },
    SetE::Choice { key: "deco", title: "Décorations festives", desc: "Autour de la vidéo sélectionnée : guirlande, sapin et sucre d'orge du 1er au 25 décembre ; guirlande dorée, champagne et confettis le 31 décembre et le 1er janvier", icon: ic::PALETTE, opts: &[("Selon la date", "auto"), ("Désactivées", "0"), ("Toujours Noël", "xmas"), ("Toujours Nouvel An", "ny")] },
    SetE::Choice { key: "density", title: "Cartes par rangée", desc: "Taille des cartes de l'accueil et des abonnements", icon: ic::VIEW_LIST, opts: &[("Comme YouTube", "0"), ("2 par rangée", "2"), ("3 par rangée", "3"), ("4 par rangée", "4")] },
    SetE::Choice { key: "card_text", title: "Taille du texte des cartes", desc: "Titre, chaîne et vues sous les miniatures", icon: ic::TUNE, opts: &[("Petite", "s"), ("Normale", "0"), ("Grande", "l")] },
    SetE::Choice { key: "thumb_q", title: "Qualité des miniatures", desc: "Auto : selon le débit de la connexion. Plus nettes (plus lourdes) ou plus légères (plus rapides)", icon: ic::HD, opts: &[("Auto", "0"), ("Légère", "light"), ("Normale", "normal"), ("Nette", "sharp")] },
    SetE::Look { id: 1, title: "Couleurs de la barre de lecture", desc: "Partie déjà lue de la barre : comme YouTube (inactive / active) ou une seule couleur, unie ou en dégradé", icon: ic::PALETTE },
    SetE::Choice { key: "time_r", title: "Temps à droite de la barre", desc: "Durée totale de la vidéo, temps restant, ou les deux", icon: ic::SCHEDULE, opts: &[("Durée totale", "total"), ("Temps restant", "left"), ("Restant / durée totale", "both")] },
    SetE::Choice { key: "time_sb", title: "Durée sans les passages SponsorBlock", desc: "Entre parenthèses après le temps : la durée de la vidéo sans les passages affichés sur la barre", icon: ic::SKIP_NEXT, opts: &[("Masquée", "0"), ("Affichée", "1")] },
    SetE::Look { id: 3, title: "Boutons du lecteur", desc: "Afficher ou masquer chaque bouton sous la barre de lecture (chaîne, description, sous-titres…)", icon: ic::SMART_DISPLAY },
    SetE::Choice { key: "clock", title: "Horloge", desc: "L'heure en haut à droite de l'écran", icon: ic::SCHEDULE, opts: &[("Masquée", "0"), ("Sur les pages", "1"), ("Pages et commandes du lecteur", "2"), ("Pages et lecteur en permanence", "3"), ("Lecteur en permanence seulement", "4")] },
    SetE::Cat { name: "Contenus", icon: ic::TUNE, desc: "Vidéos masquées, titres et miniatures DeArrow, « Je n'aime pas »" },
    SetE::Choice { key: "f_shorts", title: "Masquer les Shorts", desc: "Plus de Shorts dans l'accueil, les abonnements et la recherche (la section Shorts reste)", icon: ic::VISIBILITY_OFF, opts: &[("Non", "0"), ("Oui", "1")] },
    SetE::Choice { key: "f_seen", title: "Masquer les vidéos déjà vues", desc: "Les vidéos regardées en entier (barre rouge pleine) disparaissent des listes", icon: ic::VISIBILITY_OFF, opts: &[("Non", "0"), ("Oui", "1")] },
    SetE::Choice { key: "f_live", title: "Masquer les directs", desc: "Les directs en cours n'apparaissent plus dans les listes", icon: ic::LIVE_TV, opts: &[("Non", "0"), ("Oui", "1")] },
    SetE::Choice { key: "f_min", title: "Durée minimale", desc: "Les vidéos plus courtes sont masquées (hors Shorts et directs)", icon: ic::SCHEDULE, opts: &[("Aucune", "0"), ("1 minute", "60"), ("3 minutes", "180"), ("10 minutes", "600")] },
    SetE::Block,
    SetE::Choice { key: "dearrow_t", title: "DeArrow : titres", desc: "Titres proposés par la communauté DeArrow : plus fidèles au contenu, sans racolage", icon: ic::SUBTITLES, opts: &[("Désactivés", "0"), ("Activés", "1")] },
    SetE::Choice { key: "dearrow_i", title: "DeArrow : miniatures", desc: "Une image tirée de la vidéo, choisie par la communauté, à la place de la miniature officielle", icon: ic::SMART_DISPLAY, opts: &[("Désactivées", "0"), ("Activées", "1")] },
    SetE::Choice { key: "ryd", title: "Return YouTube Dislike", desc: "Affiche le nombre de « Je n'aime pas » masqué par YouTube (estimation de returnyoutubedislike.com)", icon: ic::THUMB_DOWN, opts: &[("Activé", "1"), ("Désactivé", "0")] },
    SetE::Cat { name: "SponsorBlock", icon: ic::SKIP_NEXT, desc: "Sponsors, intros, rappels… passés ou signalés automatiquement" },
    SetE::Sponsor,
    SetE::SbFull,
    SetE::Cat { name: "Compte et historique", icon: ic::ACCOUNT_CIRCLE, desc: "Historique YouTube, session web, positions de reprise, compte" },
    SetE::Choice { key: "hist", title: "Envoyer à l'historique YouTube", desc: "Les vidéos regardées ici apparaissent dans l'historique du compte et reprennent au même endroit ailleurs", icon: ic::HISTORY, opts: &[("Activé", "1"), ("Désactivé", "0")] },
    SetE::Action { id: 6, title: "Lier la session web", desc: "Nécessaire à l'historique : la session youtube.com de ce compte, donnée depuis un ordinateur sur la page du serveur", icon: ic::ACCOUNT_CIRCLE, button: "Lier la session" },
    SetE::Action { id: 7, title: "Oublier la session web", desc: "Le serveur efface la session web de ce compte (pour toutes ses TV) ; l'historique n'est plus envoyé", icon: ic::LOGOUT, button: "Oublier la session" },
    SetE::Choice { key: "launcher", title: "Chaînes de l'écran d'accueil", desc: "Continuer à regarder, Recommandations, Abonnements, Shorts, rubriques, Bibliothèque et Historique sur l'écran d'accueil d'Android TV (à ajouter depuis le lanceur)", icon: ic::LIVE_TV, opts: &[("Activées", "1"), ("Désactivées", "0")] },
    SetE::Choice { key: "sync", title: "Synchroniser les réglages", desc: "Mêmes réglages sur toutes les TV de ce compte (sauf DNS, qualité, formats vidéo, HDR, cast et clavier, propres à chaque TV)", icon: ic::REFRESH, opts: &[("Activée", "1"), ("Désactivée", "0")] },
    SetE::Action { id: 9, title: "Sauvegarder les réglages", desc: "Une copie des réglages de cette TV est gardée sur le serveur (les 5 dernières)", icon: ic::ADD, button: "Sauvegarder" },
    SetE::Action { id: 10, title: "Restaurer la sauvegarde", desc: "Les réglages de la dernière sauvegarde remplacent ceux de cette TV", icon: ic::REPLAY, button: "Restaurer" },
    SetE::Action { id: 2, title: "Effacer les positions de reprise", desc: "Les vidéos commencées sur cette TV repartiront du début", icon: ic::REPLAY, button: "Effacer" },
    SetE::Action { id: 11, title: "Compte par défaut", desc: "Ouvert directement au lancement de l'application, sans passer par « Qui regarde ? » (sauf compte verrouillé par un code)", icon: ic::ACCOUNT_CIRCLE, button: "" },
    SetE::Action { id: 3, title: "Changer de compte", desc: "Choisir un autre compte de cette TV ou en ajouter un", icon: ic::ACCOUNT_CIRCLE, button: "Choisir un compte" },
    SetE::Action { id: 1, title: "Se déconnecter", desc: "Cette TV oublie le compte. Vous pourrez vous reconnecter avec un code", icon: ic::LOGOUT, button: "Se déconnecter" },
    SetE::Cat { name: "Cast", icon: ic::LIVE_TV, desc: "Envoyer et piloter des vidéos depuis un téléphone" },
    SetE::Choice { key: "cast", title: "Cast depuis un téléphone", desc: "L'appli YouTube du téléphone envoie ses vidéos et sa liste de lecture à cette TV, et la pilote", icon: ic::LIVE_TV, opts: &[("Activé", "1"), ("Désactivé", "0")] },
    SetE::Choice { key: "dial", title: "Visible dans la liste de diffusion", desc: "La TV apparaît d'elle-même dans l'appli YouTube des téléphones du même réseau (DIAL)", icon: ic::SENSORS, opts: &[("Activée", "1"), ("Désactivée", "0")] },
    SetE::Action { id: 4, title: "Associer un appareil", desc: "Dans l'appli YouTube : Paramètres → Regarder sur la télé → Saisir le code TV", icon: ic::ADD, button: "Afficher le code TV" },
    SetE::Action { id: 5, title: "Oublier tous les appareils", desc: "Les téléphones associés à cette TV devront être associés de nouveau", icon: ic::CLOSE, button: "Oublier les appareils" },
    SetE::Cat { name: "Système", icon: ic::INFO, desc: "Réseau, version de l'application et serveur" },
    SetE::Choice { key: "dns", title: "DNS", desc: "Serveur DNS de la TV pour joindre les serveurs vidéo de YouTube (toujours en IPv4). Chiffré : l'opérateur ne voit plus les noms demandés (un peu plus lent la première fois)", icon: ic::DNS, opts: &[("DNS du système (opérateur)", "sys"), ("Google (8.8.8.8)", "google"), ("Cloudflare (1.1.1.1)", "cf"), ("Google chiffré", "google_tls"), ("Cloudflare chiffré", "cf_tls")] },
    SetE::Info { id: 1, title: "Version de l'application", desc: "Ultimate Smart Tube", icon: ic::SMART_DISPLAY },
    SetE::Action { id: 8, title: "Serveur", desc: "Adresse du serveur Ultimate Agent Tube de cette TV (nom .local, adresse IP, port)", icon: ic::DNS, button: "Modifier l'adresse" },
    SetE::Admin,
];

/// Durée de l'animation vidéo plein écran <-> cadre (identique côté Java).
/// Le plan vidéo matériel de la TV n'applique que la première et la dernière position d'un redimensionnement
/// continu (pilote « HWComposerMMVideo ») : la vidéo s'efface, le plan saute pendant qu'elle est cachée, un cadre
/// noir glisse vers sa place, puis la vidéo réapparaît. Fondu 0–25 %, glissement 25–75 %, retour 75–100 %.
pub const VB_MS: i32 = 440;
/// Cadre de la vidéo réduite (fiche, commentaires), mesuré sur l'appli TV.
const VBOX: (f32, f32, f32, f32) = (54.0, 219.0, 1146.0, 645.0);
/// Colonne de droite : cartes de 612 px, texte à 24 px du bord.
const PX0: f32 = 1254.0;
const PW: f32 = 612.0;
const PTX: f32 = 1278.0;
const PTW: f32 = 564.0;
const PCARD: Rgba = [1.0, 1.0, 1.0, 0.1];
const INK: Rgba = [0.06, 0.06, 0.06, 1.0];
const INK2: Rgba = [0.38, 0.38, 0.38, 1.0];

/// Vidéos suggérées (InnerTube next) : cartes à plat + vidéo suivante.
pub fn fetch_next(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(s) = q(&c, &format!("/v1/next?id={id}")) else { return };
        let auto = s.lines().find_map(|l| l.strip_prefix("a ")).map(str::to_owned);
        let items: Vec<Item> = super::parse_home(&s).into_iter().flat_map(|r| r.items).collect();
        send(Ev::Next(id, items, auto));
    });
}

pub fn fetch_comments(c: &super::Cfg, id: &str, page: Option<String>) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let p = page.as_deref().map(|p| format!("&page={p}")).unwrap_or_default();
        match q(&c, &format!("/v1/comments?id={id}{p}")) {
            Ok(s) => {
                let mut v = Vec::new();
                let mut next = None;
                for l in s.lines() {
                    if let Some(n) = l.strip_prefix("n ") {
                        next = Some(n.to_owned());
                        continue;
                    }
                    let f: Vec<&str> = l.split('\t').collect();
                    if f.len() >= 6 && f[0] == "m" {
                        v.push(Cmt { author: f[1].into(), likes: f[2].parse().unwrap_or(0), ts: f[3].parse().unwrap_or(0), replies: f[4].parse().unwrap_or(0), text: f[5].replace(" ⏎ ", " "), img: f.get(6).unwrap_or(&"").to_string(), id: f.get(7).unwrap_or(&"").to_string() });
                    }
                }
                send(Ev::Comments(id, v, next, page.is_some()));
            }
            Err(e) => send(Ev::Err(e)),
        }
    });
}

/// Réponses à un commentaire (API officielle, côté serveur).
pub fn fetch_replies(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/replies?id={id}")) {
        Ok(s) => {
            let v = s
                .lines()
                .filter_map(|l| {
                    let f: Vec<&str> = l.split('\t').collect();
                    (f.len() >= 6 && f[0] == "m").then(|| Cmt { author: f[1].into(), likes: f[2].parse().unwrap_or(0), ts: f[3].parse().unwrap_or(0), replies: 0, text: f[5].replace(" ⏎ ", " "), img: f.get(6).unwrap_or(&"").to_string(), id: f.get(7).unwrap_or(&"").to_string() })
                })
                .collect();
            send(Ev::Replies(id, v));
        }
        Err(e) => send(Ev::Err(format!("Réponses : {e}"))),
    });
}

/// Action sur un commentaire (J'aime, Je n'aime pas, réponse), par la session web du compte côté serveur ;
/// réponse publiée : réponses rechargées.
fn comment_act(c: &super::Cfg, vid: &str, cid: &str, act: &str, text: &str, ok: Option<String>) {
    let (c, vid, cid, act, text) = (c.clone(), vid.to_owned(), cid.to_owned(), act.to_owned(), text.to_owned());
    thread::spawn(move || {
        let path = format!("/v1/comment_act?dev={}&id={vid}&c={}&a={act}&t={}", c.dev, enc(&cid), enc(&text));
        match q(&c, &path) {
            Ok(_) => {
                if let Some(m) = ok {
                    send(Ev::Msg(m));
                }
                if act == "reply" {
                    fetch_replies(&c, &cid);
                }
            }
            Err(e) => send(Ev::Msg(format!("Action impossible : {e}"))),
        }
    });
}

/// Publication d'un commentaire dicté (session web du compte, côté serveur), puis commentaires rechargés.
fn post_comment(c: &super::Cfg, vid: &str, text: &str, ck: Option<String>) {
    let (c, vid, text) = (c.clone(), vid.to_owned(), text.to_owned());
    thread::spawn(move || {
        let path = format!("/v1/comment_post?dev={}&id={vid}&t={}", c.dev, enc(&text));
        match net::http_post(&c.srv, &path, ck.as_deref().unwrap_or("")) {
            Ok(_) => {
                send(Ev::Msg("Commentaire publié".into()));
                fetch_comments(&c, &vid, None);
            }
            Err(e) => send(Ev::Msg(format!("Commentaire non publié : {e}"))),
        }
    });
}

pub fn fetch_channel(c: &super::Cfg, ch: &str) {
    let (c, ch) = (c.clone(), ch.to_owned());
    thread::spawn(move || match q(&c, &format!("/v1/channel?ch={ch}")) {
        Ok(s) => {
            let mut k = Chan { id: ch.clone(), ..Default::default() };
            for l in s.lines() {
                let f: Vec<&str> = l.split('\t').collect();
                // page de l'appli TV : rangées « r » et cartes « h »
                if f.len() >= 2 && f[0] == "r" {
                    k.rows.push(Row { title: f[1].into(), items: vec![] });
                    continue;
                }
                if f.len() >= 8 && f[0] == "h" {
                    if let Some(r) = k.rows.last_mut() {
                        r.items.extend(parse_rows(&format!("r\t\n{l}")).into_iter().flat_map(|r| r.items));
                    }
                    continue;
                }
                // repli API officielle : « f »
                if f.len() >= 8 && f[0] == "f" {
                    let ts: i64 = f[2].parse().unwrap_or(0);
                    let views = super::views(f[3].parse().unwrap_or(0));
                    k.items.push(Item { id: f[1].into(), ts, ch: f[4].into(), title: f[5].into(), short: f[6] == "1", dur: f[7].into(), meta: format!("{views} • {}", super::age(ts)), live: false, ..Default::default() });
                    continue;
                }
                // clés « X valeur » seulement (la ligne « S TAB jeton » de suite d'une rangée passait pour
                // l'abonnement et remettait « S'abonner »)
                if l.as_bytes().get(1) != Some(&b' ') {
                    continue;
                }
                let (key, x) = l.split_at(l.len().min(2));
                match key.trim() {
                    "n" => k.name = x.into(),
                    "s" => match x.parse() {
                        Ok(n) => k.subs = n,
                        Err(_) => k.subs_txt = x.into(),
                    },
                    "S" => k.subbed = x == "1",
                    "O" => k.own = x == "1",
                    "k" => k.count = x.parse().unwrap_or(0),
                    "h" | "H" => k.handle = x.into(),
                    "d" => k.desc = x.into(),
                    "B" => k.banner = x.into(),
                    "G" => k.game = x == "1",
                    "m" => k.mix = Some(x.into()),
                    "J" => k.joined = x.into(),
                    "V" => k.videos = x.trim().parse().unwrap_or(0),
                    "W" => k.views = x.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
            k.rows.retain(|r| !r.items.is_empty());
            if k.subs_txt.is_empty() && k.subs > 0 {
                k.subs_txt = format!("{} d'abonnés", count(k.subs));
            }
            send(Ev::Chan(k));
        }
        Err(e) => send(Ev::Err(format!("Chaîne : {e}"))),
    });
}

/// Bannière de chaîne (plein écran, 1280×720).
/// Image à une taille donnée (jaquette de jeu 426×594, icône de rangée 88×88), recadrée au centre par le serveur.
pub fn fetch_img_sized(c: &super::Cfg, u: &str, w: u32, h: u32) {
    let (c, u) = (c.clone(), u.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http_img(&c.srv, &format!("/v1/img?u={}&w={w}&h={h}", enc(&u))) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(u, i.width as i32, i.height as i32, px));
    });
}

pub fn fetch_banner(c: &super::Cfg, u: &str) {
    let (c, u) = (c.clone(), u.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http_img(&c.srv, &format!("/v1/img?u={u}&w=1280&h=720")) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(u, i.width as i32, i.height as i32, px));
    });
}

/// Rangées d'une page de chaîne : vidéos puis Shorts.
pub fn chan_rows(k: &Chan) -> Vec<Row> {
    if !k.rows.is_empty() {
        return k.rows.clone();
    }
    let (s, v): (Vec<Item>, Vec<Item>) = k.items.iter().cloned().partition(|x| x.short);
    [("Vidéos", v), ("Shorts", s)].into_iter().filter(|r| !r.1.is_empty()).map(|(t, items)| Row { title: t.into(), items }).collect()
}

fn act(c: &super::Cfg, path: String) {
    let c = c.clone();
    thread::spawn(move || {
        if let Err(e) = q(&c, &path) {
            send(Ev::Err(format!("Action impossible : {e}")));
        }
    });
}

impl St {
    /// Fiche de la vidéo en cours (description, compteurs, chaîne) + avatar de la chaîne.
    pub(super) fn info_for(&mut self, id: &str) {
        if self.info.as_ref().is_some_and(|i| i.id == id) {
            return;
        }
        self.info = None;
        fetch_info(&self.c, id);
    }

    pub(super) fn want_avatar(&mut self, ch: &str) {
        if !ch.is_empty() && !self.avatars.contains_key(ch) && self.avatar_asked.insert(ch.to_owned()) {
            fetch_avatar(&self.c, ch);
        }
    }

    pub(super) fn open_channel(&mut self, ch: &str) {
        if ch.is_empty() {
            self.toast("Chaîne inconnue");
            return;
        }
        if self.tab != 2 {
            self.prev = Some((self.tab, self.r, self.cols.clone()));
            self.chan_stack.clear();
        } else if let Some(k) = self.chan.clone().filter(|k| k.id != ch) {
            // chaîne ouverte depuis une chaîne : Retour reviendra sur celle-ci, à la même place
            self.chan_stack.push((k, self.chan_rows.clone(), self.r, self.cols.clone()));
        }
        self.tab = 2;
        self.rail = false;
        self.hdr = true;
        self.chan = Some(Chan { id: ch.into(), ..Default::default() });
        self.hb = 0;
        self.rdrop = None;
        self.chan_about = false;
        // cloche du bouton « Abonné » : état des notifications de la chaîne
        self.rnotif_asked = ch.to_owned();
        fetch_notif(&self.c, ch, self.web_cookie.clone());
        self.chan_rows.clear();
        self.reset_focus();
        self.want_avatar(ch);
        fetch_channel(&self.c, ch);
    }

    pub(super) fn close_channel(&mut self) {
        // chaîne ouverte depuis une autre chaîne : retour à la précédente
        if let Some((k, rows, r, cols)) = self.chan_stack.pop() {
            let id = k.id.clone();
            self.chan = Some(k);
            self.chan_rows = rows;
            self.hdr = r == 0;
            self.hb = 0;
            self.rdrop = None;
            self.chan_about = false;
            self.rnotif_asked = id.clone();
            fetch_notif(&self.c, &id, self.web_cookie.clone());
            self.reset_focus();
            if cols.len() == self.chan_rows.len() {
                self.r = r;
                self.cols = cols;
                self.ax.clear();
                self.ay.snap(r as f32);
            }
            return;
        }
        let (tab, r, cols) = self.prev.take().unwrap_or((0, 0, vec![]));
        self.tab = tab;
        self.chan = None;
        self.hdr = false;
        self.reset_focus();
        if cols.len() == self.rows().len() {
            self.r = r;
            self.cols = cols;
            self.ax.clear();
            self.ay.snap(r as f32);
        }
        // chaîne ouverte depuis le lecteur : retour à la vidéo, reprise à la même position (comme YouTube)
        if let Some(id) = self.chan_ret.take() {
            self.play(id, None);
        }
        // … ou depuis un Short : retour sur ce Short, sa colonne « chaîne » sélectionnée
        if std::mem::take(&mut self.chan_reel) {
            self.reel = true;
            self.rfoc = 6;
            self.play_reel(self.ridx);
        }
    }

    fn toggle_rate(&mut self, want: &str) {
        let Some(i) = self.info.as_mut() else { return };
        let new = if i.rating == want { "none" } else { want };
        if i.rating == "like" {
            i.likes = i.likes.saturating_sub(1);
        }
        if new == "like" {
            i.likes += 1;
        }
        i.rating = new.into();
        act(&self.c, format!("/v1/rate?id={}&r={new}", i.id));
    }

    /// S'abonner : immédiat. Se désabonner : demande confirmation (comme l'appli YouTube).
    pub(super) fn toggle_sub(&mut self, ch: &str) {
        let subbed = self.chan.as_ref().filter(|k| k.id == ch).map(|k| k.subbed).or_else(|| self.info.as_ref().filter(|i| i.ch == ch).map(|i| i.subbed));
        if subbed == Some(true) {
            let name = self.chan.as_ref().filter(|k| k.id == ch).map(|k| k.name.clone()).or_else(|| self.info.as_ref().map(|i| i.ch_name.clone())).unwrap_or_default();
            self.confirm = Some((ch.to_owned(), name));
            return;
        }
        self.do_toggle_sub(ch);
    }

    /// Fenêtre de confirmation : OK confirme, toute autre touche annule.
    pub(super) fn key_confirm(&mut self, k: i32) -> bool {
        if let Some((ch, name)) = self.confirm.take() {
            self.confirm_text = Some(name);
            if matches!(k, 23 | 66 | 96) {
                if let Some(a) = ch.strip_prefix("hist:") {
                    self.confirm_text = None;
                    if a != "clear" {
                        self.hpaused = a == "pause";
                        self.hist_act = Some(Instant::now());
                    }
                    if let Some(ck) = self.web_cookie.clone() {
                        hist_ctl(&self.c, ck, match a {
                            "pause" => "pause",
                            "resume" => "resume",
                            _ => "clear",
                        });
                    }
                } else if let Some(id) = ch.strip_prefix("fb:") {
                    let text = self.confirm_text.take().unwrap_or_default();
                    menu_act(&self.c, format!("/v1/feedback?id={id}&v={}&k={}&t={}", enc(option_env!("UT_VN").unwrap_or(env!("CARGO_PKG_VERSION"))), enc("Message dicté"), enc(&text)), Some("Merci ! Avis envoyé".into()));
                } else if let Some((vid, cid)) = ch.strip_prefix("reply:").and_then(|r| r.split_once(':')) {
                    let text = self.confirm_text.take().unwrap_or_default();
                    comment_act(&self.c, vid, cid, "reply", &text, Some("Réponse publiée".into()));
                } else if let Some(vid) = ch.strip_prefix("comment:") {
                    let text = self.confirm_text.take().unwrap_or_default();
                    post_comment(&self.c, vid, &text, self.web_cookie.clone());
                } else if let Some(r) = ch.strip_prefix("creport:") {
                    let f: Vec<&str> = r.split(':').collect();
                    if f.len() == 3 {
                        menu_act(&self.c, format!("/v1/comment_report?id={}&c={}&r={}", f[0], enc(f[1]), f[2]), Some("Commentaire signalé à YouTube".into()));
                    }
                    self.creport = None;
                } else if let Some(r) = ch.strip_prefix("report:") {
                    let f: Vec<&str> = r.split(':').collect();
                    if f.len() == 3 {
                        menu_act(&self.c, format!("/v1/report?id={}&r={}&s={}", f[0], f[1], f[2]), Some("Vidéo signalée à YouTube".into()));
                    }
                } else {
                    self.do_toggle_sub(&ch);
                }
            }
        }
        true
    }

    pub(super) fn draw_confirm(&self, gl: &mut Gl) {
        let Some((key, name)) = &self.confirm else { return };
        let report = key.starts_with("report:");
        let (q, btn) = if key == "hist:clear" {
            ("Effacer tout l'historique des vidéos regardées ? Cette action est irréversible.".to_owned(), "Tout effacer")
        } else if key == "hist:pause" {
            ("Suspendre l'historique des vidéos regardées sur tous les appareils ?".to_owned(), "Suspendre")
        } else if key == "hist:resume" {
            ("Activer l'historique des vidéos regardées ?".to_owned(), "Activer")
        } else if key.starts_with("comment:") {
            (format!("Publier ce commentaire ? « {name} »"), "Publier")
        } else if key.starts_with("reply:") {
            (format!("Publier cette réponse ? « {name} »"), "Répondre")
        } else if key.starts_with("fb:") {
            (format!("Envoyer cet avis sur l'appli ? « {name} »"), "Envoyer")
        } else if key.starts_with("creport:") {
            (format!("Signaler ce commentaire à YouTube pour « {name} » ?"), "Signaler")
        } else if report {
            (format!("Signaler cette vidéo à YouTube pour « {name} » ?"), "Signaler")
        } else {
            (format!("Se désabonner de {name} ?"), "Se désabonner")
        };
        gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.6]);
        let (w, h) = (760.0, 300.0);
        let (x, y) = ((gl.w - w) / 2.0, (gl.h - h) / 2.0);
        gl.rrect(x, y, w, h, 28.0, [0.13, 0.13, 0.13, 1.0]);
        gl.text_wrap(&q, x + 48.0, y + 84.0, 44.0, 34, 1, WHITE, w - 96.0, 2);
        let bw = gl.measure(btn, 26, 1) + 56.0;
        gl.rrect(x + w - bw - 48.0, y + h - 104.0, bw, 60.0, 30.0, WHITE);
        gl.text(btn, x + w - bw - 20.0, y + h - 64.0, 26, 1, BLACK, bw);
    }

    fn do_toggle_sub(&mut self, ch: &str) {
        let now = if let Some(k) = self.chan.as_mut().filter(|k| k.id == ch) {
            k.subbed = !k.subbed;
            k.subbed
        } else if let Some(i) = self.info.as_mut().filter(|i| i.ch == ch) {
            i.subbed = !i.subbed;
            i.subbed
        } else {
            return;
        };
        if let Some(i) = self.info.as_mut().filter(|i| i.ch == ch) {
            i.subbed = now;
        }
        if let Some(k) = self.chan.as_mut().filter(|k| k.id == ch) {
            k.subbed = now;
        }
        self.toast(if now { "Abonnement ajouté" } else { "Abonnement retiré" });
        act(&self.c, format!("/v1/sub?ch={ch}&on={}", now as u8));
    }

    /// Avancement (adouci) de la réduction de la vidéo : 0 plein écran, 1 cadre.
    fn vb_u(&self) -> f32 {
        (self.vb.2.elapsed().as_secs_f32() * 1000.0 / VB_MS as f32).min(1.0)
    }

    /// Position du cadre : 0 = vidéo à sa place normale, 1 = cadre de la fiche.
    pub(super) fn vid_p(&self) -> f32 {
        let (a, b, _) = self.vb;
        let t = ((self.vb_u() - 0.25) / 0.5).clamp(0.0, 1.0);
        a + (b - a) * (1.0 - (1.0 - t).powi(3))
    }

    /// Voile noir sur la vidéo pendant la transition.
    pub(super) fn vid_cover(&self) -> f32 {
        if self.vb.0 == self.vb.1 {
            return 0.0;
        }
        let u = self.vb_u();
        if u < 0.25 { u / 0.25 } else if u < 0.75 { 1.0 } else { (1.0 - u) / 0.25 }
    }

    /// Vidéo réduite (menu ⚙, panneaux) : cadre VBOX, au format de la vidéo (centrée, sans étirer).
    pub(super) fn vbox(&self) -> (f32, f32, f32, f32) {
        let (x, y, w, h) = VBOX;
        let Some(r) = self.playing_id.as_ref().and_then(|id| self.res.get(id)).filter(|r| r.0.w > 0 && r.0.h > 0) else { return VBOX };
        let ratio = r.0.w as f32 / r.0.h as f32;
        if (ratio - w / h).abs() < 0.03 {
            VBOX
        } else if ratio < w / h {
            let nw = (h * ratio).round();
            ((x + (w - nw) / 2.0).round(), y, nw, h)
        } else {
            let nh = (w / ratio).round();
            (x, (y + (h - nh) / 2.0).round(), w, nh)
        }
    }

    pub(super) fn vid_to(&mut self, to: f32) {
        let cur = self.vid_p();
        self.vb = (cur, to, Instant::now());
        let (x, y, w, h) = if to > 0.5 { self.vbox() } else { self.play_rect() };
        // le plan vidéo saute une fois la vidéo cachée (voir VB_MS)
        self.vbr = Some((x as i32, y as i32, w as i32, h as i32));
    }

    /// Appelé à chaque image : déplace le plan vidéo quand le voile est opaque.
    pub(super) fn vb_tick(&mut self) {
        if self.vbr.is_some() && self.vb_u() >= 0.25 {
            if let Some((x, y, w, h)) = self.vbr.take() {
                crate::jv::vr(x, y, w, h, 0);
            }
        }
    }

    /// Vidéo remise en plein écran sans animation (fin de lecture).
    pub(super) fn full_video(&mut self) {
        if self.vid_p() > 0.0 || self.vb.1 > 0.0 || self.vbr.is_some() {
            self.vb = (0.0, 0.0, Instant::now());
            self.vbr = None;
            let (x, y, w, h) = self.play_rect();
            crate::jv::vr(x as i32, y as i32, w as i32, h as i32, 0);
        }
        self.pstack.clear();
    }

    fn close_panel(&mut self) {
        self.panel = 0;
        self.pstack.clear();
        if self.reel {
            return;
        }
        self.vid_to(0.0);
        self.show_ov();
    }

    /// Sous-panneau (commentaires, description complète, chaîne) : Retour revient au précédent.
    fn push_panel(&mut self, p: u8) {
        self.pstack.push((self.panel, self.pfocus));
        self.open_panel(p);
    }

    fn open_panel(&mut self, p: u8) {
        if self.panel == 0 && !self.reel {
            self.vid_to(1.0);
        }
        self.panel = p;
        self.pscroll = 0;
        self.pfocus = 0;
        self.apan.snap(0.0);
        self.desc_wrap.clear();
        if p == 1 || p == 2 {
            let id = self.info.as_ref().map(|i| i.id.clone()).or_else(|| self.playing_id.clone()).unwrap_or_default();
            if self.comments_for.as_deref() != Some(id.as_str()) {
                self.comments.clear();
                self.cnext = None;
                self.comments_for = Some(id.clone());
                self.cload = true;
                fetch_comments(&self.c, &id, None);
            }
        }
    }

    /// Touches dans les panneaux : 1 fiche (chaîne, description, commentaires), 2 commentaires,
    /// 3 description complète, 4 chaîne (abonnement, accéder à la chaîne).
    fn key_panel(&mut self, k: i32) -> bool {
        if self.panel == 7 && k == 21 && matches!(self.pfocus, 2 | 3) {
            self.pfocus -= 1;
            return true;
        }
        if matches!(k, 4 | 111 | 21) {
            match self.pstack.pop() {
                Some((p, f)) => {
                    self.panel = p;
                    self.pfocus = f;
                    self.apan.snap(0.0);
                }
                None => self.close_panel(),
            }
            return true;
        }
        let ok = matches!(k, 23 | 66 | 96);
        match self.panel {
            1 => match k {
                19 => self.pfocus = self.pfocus.saturating_sub(1),
                20 => self.pfocus = (self.pfocus + 1).min(2),
                _ if ok => match self.pfocus {
                    0 => self.push_panel(4),
                    1 => self.push_panel(3),
                    _ => self.push_panel(2),
                },
                _ => {}
            },
            5 => {
                if ok {
                    self.push_panel(3);
                }
            }
            2 => match k {
                19 => self.pfocus = self.pfocus.saturating_sub(1),
                // « Commenter en tant que … » : dictée (comme « Utiliser la voix » de l'appli TV), puis confirmation
                _ if ok && self.pfocus == 0 => {
                    self.vfor = 1;
                    self.start_voice();
                }
                _ if ok => {
                    let k = self.pfocus - 1;
                    if let Some(c) = self.comments.get(k).cloned() {
                        self.copen = k;
                        self.push_panel(7);
                        self.cowrap.clear();
                        if self.creplies_for != c.id {
                            self.creplies_for = c.id.clone();
                            self.creplies.clear();
                            self.crwrap.clear();
                            if c.replies > 0 && !c.id.is_empty() {
                                fetch_replies(&self.c, &c.id);
                            }
                        }
                    }
                }
                20 => {
                    let n = self.comments.len() + 1;
                    self.pfocus = (self.pfocus + 1).min(n.saturating_sub(1));
                    // on charge la suite en approchant de la fin
                    if !self.cload && self.pfocus + 4 >= self.comments.len() {
                        if let (Some(n), Some(id)) = (self.cnext.clone(), self.comments_for.clone()) {
                            self.cload = true;
                            fetch_comments(&self.c, &id, Some(n));
                        }
                    }
                }
                _ => {}
            },
            3 => match k {
                19 => self.pscroll = self.pscroll.saturating_sub(1),
                20 => self.pscroll = (self.pscroll + 1).min(self.desc_wrap.len().saturating_sub(24)),
                _ => {}
            },
            // commentaire ouvert : 0 texte (défile), 1-3 J'aime / Je n'aime pas / Signaler, 4 Répondre, 5+ réponses
            7 => {
                let total = self.cowrap.len();
                let nr = self.creplies.len();
                match (k, self.pfocus) {
                    (20, 0) if self.pscroll + 12 < total => self.pscroll = (self.pscroll + 4).min(total - 12),
                    (20, 0) => self.pfocus = 1,
                    (20, 1..=3) => self.pfocus = 4,
                    (20, f) if f >= 4 && f < 4 + nr => self.pfocus = f + 1,
                    (19, 0) => self.pscroll = self.pscroll.saturating_sub(4),
                    (19, 1..=3) => self.pfocus = 0,
                    (19, 4) => self.pfocus = 1,
                    (19, f) if f > 4 => self.pfocus = f - 1,
                    (22, 1 | 2) => self.pfocus += 1,
                    // J'aime / Je n'aime pas : bascule (un second appui retire l'avis), par la session web
                    _ if ok && matches!(self.pfocus, 1 | 2) => {
                        let Some(c) = self.comments.get(self.copen).cloned() else { return true };
                        let vid = self.comments_for.clone().unwrap_or_default();
                        if self.web_cookie.is_none() || c.id.is_empty() {
                            self.toast("Liez la session web dans les Paramètres pour réagir aux commentaires");
                            return true;
                        }
                        let want: i8 = if self.pfocus == 1 { 1 } else { -1 };
                        let cur = self.cm_vote.get(&c.id).copied().unwrap_or(0);
                        let (act, new) = match (want, cur) {
                            (1, 1) => ("unlike", 0),
                            (-1, -1) => ("undislike", 0),
                            (1, _) => ("like", 1),
                            _ => ("dislike", -1),
                        };
                        self.cm_vote.insert(c.id.clone(), new);
                        let s: String = self.cm_vote.iter().filter(|x| *x.1 != 0).map(|(k, v)| format!("{k}\t{v}\n")).collect();
                        let _ = std::fs::write(format!("{}/cmvote.txt", self.c.files), s);
                        comment_act(&self.c, &vid, &c.id, act, "", None);
                    }
                    // Signaler : motifs du site (session web), puis confirmation avant l'envoi
                    _ if ok && self.pfocus == 3 => {
                        let Some(c) = self.comments.get(self.copen).cloned() else { return true };
                        let vid = self.comments_for.clone().unwrap_or_default();
                        if self.web_cookie.is_none() || c.id.is_empty() {
                            self.toast("Liez la session web dans les Paramètres pour signaler un commentaire");
                            return true;
                        }
                        self.reasons.clear();
                        self.creport = Some((vid.clone(), c.id.clone()));
                        fetch_creasons(&self.c, &vid, &c.id);
                        self.sheet_back = None;
                        self.sheet = 9;
                        self.sheet_i = 0;
                    }
                    // Répondre : dictée (comme « Commenter »), puis confirmation
                    _ if ok && self.pfocus == 4 => {
                        if self.web_cookie.is_none() {
                            self.toast("Liez la session web dans les Paramètres pour répondre");
                        } else {
                            self.vfor = 2;
                            self.start_voice();
                        }
                    }
                    _ => {}
                }
            }
            _ => match k {
                19 => self.pfocus = 0,
                20 => self.pfocus = 1,
                _ if ok => {
                    let ch = self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default();
                    if self.pfocus == 0 {
                        self.toggle_sub(&ch);
                    } else {
                        self.chan_ret = self.playing_id.clone();
                        self.stop_playing();
                        self.open_channel(&ch);
                    }
                }
                _ => {}
            },
        }
        true
    }

    /// Touches du lecteur : barre de progression + boutons (chaîne, description, abonnement,
    /// précédente / lecture / suivante, j'aime, je n'aime pas, commentaires).
    /// Image par image, en pause (CH+ / Page+ : suivante, CH- / Page- : précédente). Le décodeur est en mode
    /// tunnel (image calée sur l'horloge du son) : on relance la lecture son coupé le temps d'une image, puis pause
    /// (en arrière : saut d'une image avant, même principe).
    #[allow(dead_code)]
    fn frame_step(&mut self, fwd: bool) {
        if self.fstep.is_some() || self.playing.as_ref().is_some_and(|p| p.live) {
            return;
        }
        let Some(pos) = crate::play_pos_ms() else { return };
        let fps = self.playing_id.as_ref().and_then(|id| self.res.get(id)).map_or(30.0, |r| r.0.fps.max(1) as f64);
        let fr = (1000.0 / fps).round() as i64;
        let was = crate::play::MUTE.load(std::sync::atomic::Ordering::Relaxed);
        crate::set_mute(true);
        // recherche précise sur l'image voulue (le décodeur jette les images d'avant), lecture le temps de
        // l'afficher, puis pause ; position de départ : la dernière image montrée (pas l'horloge, en avance)
        let from = self.fstep_at.unwrap_or(pos);
        let t = if fwd { from + fr } else { (from - fr).max(0) };
        if !crate::play_seek(t) {
            crate::set_mute(was);
            return;
        }
        self.seek_last = Some((t, Instant::now()));
        self.fstep_at = Some(t);
        crate::play::pause_now(false);
        let target = t;
        self.fstep = Some((target, Instant::now(), !fwd, was));
        self.ov_until = Instant::now() + Duration::from_secs(4);
    }

    /// Fin d'un pas d'image : la position visée est atteinte (et l'image a eu le temps de s'afficher) → pause,
    /// son rétabli. true = à redessiner.
    pub(super) fn tick_fstep(&mut self) -> bool {
        let Some((target, at, back, was)) = self.fstep else { return false };
        let el = at.elapsed();
        let pos = crate::play_pos_ms().unwrap_or(0);
        let _ = back;
        // l'horloge part de l'image visée : dès qu'elle avance, l'image est à l'écran → pause (explicite)
        if (pos > target && el >= Duration::from_millis(30)) || el > Duration::from_secs(3) || self.playing.is_none() {
            self.fstep = None;
            if self.playing.is_some() {
                crate::play::pause_now(true);
                self.paused = true;
            }
            crate::set_mute(was);
            return true;
        }
        // pendant le pas : on garde la main (aucune autre action ne relance la lecture)
        self.paused = true;
        false
    }

    /// Vidéo en cours : (musique, podcast, lancée depuis la rubrique Musique, depuis Podcasts). Musique : catégorie
    /// YouTube 10, titre musical (♪), carte carrée, ou rubrique Musique ; podcast : rubrique Podcasts ou page
    /// Podcasts de la Bibliothèque (YouTube ne donne pas de catégorie « podcast »).
    pub(super) fn av_kind(&self) -> (bool, bool, bool, bool) {
        let src_m = self.in_music();
        let src_p = self.tab == 4 && self.lstack.iter().any(|p| p.b == "FEtopics_podcasts" || p.b == "FEcollection_podcasts" || p.b.contains("~Podcasts"));
        let id = self.playing_id.clone().unwrap_or_default();
        let it = self.find_item(&id);
        let m = src_m
            || self.info.as_ref().is_some_and(|i| i.id == id && i.cat == "10")
            || it.as_ref().is_some_and(|x| x.badges.split(',').any(|b| matches!(b, "AUDIO" | "SQUARE")));
        (m, src_p, src_m, src_p)
    }

    /// Réglage « Mode audio seul automatique » appliqué à la vidéo en cours.
    pub(super) fn audio_auto(&self) -> bool {
        let (m, p, sm, sp) = self.av_kind();
        match self.pref("audio_auto") {
            "src_m" => sm,
            "src_p" => sp,
            "src_mp" => sm || sp,
            "m" => m,
            "p" => p,
            "mp" => m || p,
            _ => false,
        }
    }

    /// Écran du mode audio seul (sous les commandes) : miniature en fond très atténuée, vignette au centre, titre,
    /// chaîne et « Mode audio seul ». La vidéo continue dessous (son et position inchangés).
    pub(super) fn draw_audio_only(&mut self, gl: &mut Gl) {
        let id = self.playing_id.clone().unwrap_or_default();
        gl.rect(0.0, 0.0, 1920.0, 1080.0, [0.03, 0.03, 0.03, 1.0]);
        if let Some(&t) = self.tex.get(&id) {
            gl.image(t, 0.0, 0.0, 1920.0, 1080.0, 0.18);
            gl.grad(0.0, 540.0, 1920.0, 540.0, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.7]);
            gl.rimage(t, 640.0, 150.0, 640.0, 360.0, 24.0, 1.0);
        } else {
            gl.rrect(640.0, 150.0, 640.0, 360.0, 24.0, [0.15, 0.15, 0.15, 1.0]);
            gl.icon(ic::MUSIC_NOTE, 960.0, 330.0, 120, true, FOC);
        }
        // commandes affichées : leur titre suffit (le texte du dessous passerait sous la barre)
        if self.ov_visible() {
            return;
        }
        let title = self.info.as_ref().filter(|i| i.id == id).map(|i| i.title.clone()).filter(|t| !t.is_empty()).or_else(|| self.playing.as_ref().map(|p| p.title.clone())).unwrap_or_default();
        for (k, l) in wrap(gl, &title, 44, 2, 1200.0, 2).iter().enumerate() {
            let w = gl.measure(l, 44, 2);
            gl.text(l, 960.0 - w / 2.0, 590.0 + 56.0 * k as f32, 44, 2, FOC, 1300.0);
        }
        let ch = self.info.as_ref().filter(|i| i.id == id).map(|i| i.ch_name.clone()).unwrap_or_default();
        let w = gl.measure(&ch, 30, 0);
        gl.text(&ch, 960.0 - w / 2.0, 700.0, 30, 0, TXT, 1200.0);
        let l = "Mode audio seul";
        let w = gl.measure(l, 24, 1) + 34.0;
        gl.icon(ic::MUSIC_NOTE, 960.0 - w / 2.0 + 12.0, 752.0, 26, true, TXT);
        gl.text(l, 960.0 - w / 2.0 + 34.0, 761.0, 24, 1, TXT, 600.0);
    }

    /// Économiseur d'écran (réglage, minutes) : sans touche depuis ce temps et hors lecture, il s'affiche ; tant
    /// qu'il est réglé, l'écran est gardé allumé (rappel toutes les 20 s : un aperçu arrêté le relâche).
    pub(super) fn tick_saver(&mut self) -> bool {
        let min: u64 = self.pref("saver").parse().unwrap_or(0);
        if min == 0 || self.playing.is_some() || self.reel {
            return self.saver.take().is_some();
        }
        if self.saver_keep.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            self.saver_keep = Some(Instant::now());
            crate::jv::keep_on(true);
        }
        if self.saver.is_none() && self.last_input.elapsed() > Duration::from_secs(min * 60) && self.pv.is_none() {
            self.saver = Some(Instant::now());
        }
        self.saver.is_some()
    }

    /// Économiseur : les vidéos recommandées (accueil ; sinon les abonnements) en plein écran, l'une après l'autre (7 s,
    /// fondu enchaîné d'1 s, lent zoom), titre et chaîne en bas à gauche sur un dégradé, horloge en haut à droite.
    pub(super) fn draw_saver(&mut self, gl: &mut Gl) {
        let pool: Vec<Item> = {
            let ok = |x: &&Item| x.id.len() == 11 && !x.short && !x.live;
            let src = if self.home.iter().any(|r| r.items.iter().any(|x| ok(&x))) { &self.home } else { &self.subs };
            // rangées de l'accueil entrelacées (1re vidéo de chaque rangée, puis la 2e…) : des recommandations variées
            // dès le début, pas toute une rangée « Musique » d'affilée ; sans doublon
            let rows: Vec<Vec<&Item>> = src.iter().map(|r| r.items.iter().filter(ok).collect()).collect();
            let mut seen = std::collections::HashSet::new();
            let mut v = Vec::new();
            for k in 0..rows.iter().map(Vec::len).max().unwrap_or(0) {
                for r in &rows {
                    if let Some(x) = r.get(k).filter(|x| seen.insert(x.id.as_str())) {
                        v.push((*x).clone());
                    }
                }
            }
            v.truncate(60);
            v
        };
        let t = self.saver.map_or(0.0, |s| s.elapsed().as_secs_f32());
        gl.rect(0.0, 0.0, 1920.0, 1080.0, BLACK);
        if pool.is_empty() {
            self.draw_clock(gl, 1860.0, 118.0, false);
            gl.present(BLACK);
            return;
        }
        let (per, fade) = (7.0f32, 1.0f32);
        let i = (t / per) as usize;
        let ph = t % per;
        let url = |id: &str| format!("https://i.ytimg.com/vi/{id}/hq720.jpg?sv=1");
        for k in [i, i + 1] {
            self.want_img_sized(&url(&pool[k % pool.len()].id), 1280, 720);
        }
        let show = |gl: &mut Gl, k: usize, a: f32, age: f32| {
            let it = &pool[k % pool.len()];
            if let Some(&tx) = self.avatars.get(&url(&it.id)).or_else(|| self.tex.get(&it.id)) {
                // lent zoom (8 % sur la durée d'une image)
                let z = 1.0 + 0.08 * (age / (per + fade)).clamp(0.0, 1.0);
                let (w, h) = (1920.0 * z, 1080.0 * z);
                gl.image(tx, (1920.0 - w) / 2.0, (1080.0 - h) / 2.0, w, h, a);
            }
        };
        show(gl, i, 1.0, ph + fade);
        if ph > per - fade {
            show(gl, i + 1, (ph - (per - fade)) / fade, ph - (per - fade));
        }
        gl.grad(0.0, 640.0, 1920.0, 440.0, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.85]);
        let it = &pool[if ph > per - fade / 2.0 { (i + 1) % pool.len() } else { i % pool.len() }];
        for (k, l) in wrap(gl, &it.title, 48, 2, 1400.0, 2).iter().enumerate() {
            gl.text(l, 96.0, 940.0 + 60.0 * k as f32 - 60.0 * (it.title.len() > 60) as u8 as f32, 48, 2, FOC, 1500.0);
        }
        gl.text(&it.ch, 96.0, 1020.0, 30, 0, TXT, 1200.0);
        // horloge lisible sur une image claire : léger voile en haut
        gl.grad(0.0, 0.0, 1920.0, 240.0, [0.0, 0.0, 0.0, 0.55], [0.0, 0.0, 0.0, 0.0]);
        self.draw_clock(gl, 1860.0, 118.0, false);
        gl.present(BLACK);
    }

    pub(super) fn key_play(&mut self, k: i32) -> bool {
        // IMAGE PAR IMAGE DÉSACTIVÉE (28 nov., trop instable ; à reprendre dans une prochaine version) :
        // if !matches!(k, 166 | 167 | 92 | 93) && !self.paused {
        //     self.fstep_at = None;
        // }
        // // image par image (en pause seulement) : CH+ / Page+ suivante, CH- / Page- précédente
        // if matches!(k, 166 | 167 | 92 | 93) {
        //     if self.paused && !self.ended {
        //         self.frame_step(matches!(k, 166 | 92));
        //     }
        //     return true;
        // }
        // touches 0 à 9 (comme le clavier sur youtube.com) : 0 début, 1 à 9 : 10 % à 90 % de la vidéo ;
        // en pause, la vidéo y reste (image calée sur la nouvelle position)
        if let (7..=16 | 144..=153, Some(p)) = (k, self.playing.as_ref()) {
            if p.live || p.dur <= 0 || self.sheet != 0 {
                return true;
            }
            let n = if k >= 144 { k - 144 } else { k - 7 } as i64;
            let t = p.dur as i64 * n / 10;
            if self.ended {
                self.ended = false;
                self.upnext = None;
            }
            if self.paused {
                self.seek_hold = Some(Instant::now());
            }
            crate::play_seek(t);
            self.seek_last = Some((t, Instant::now()));
            self.show_ov();
            return true;
        }
        // écran de fin : navigation (Haut sur « Liens dans la vidéo », ou vidéo terminée), carte « À suivre », ✕
        if self.es_nav || self.upnext.is_some() {
            if let Some(r) = self.key_end(k) {
                return r;
            }
        } else if k == 19 && !self.ov_visible() && self.aov.v < 0.05 && self.es_visible() {
            // « Liens dans la vidéo » : la vidéo se met en pause le temps de choisir, commandes du lecteur masquées
            self.es_nav = true;
            self.ov_until = Instant::now();
            self.ov_hide = true;
            self.aov.snap(0.0);
            self.es_foc = self.end_targets().first().map_or(ES_CARD, |t| t.0);
            if !self.paused && !self.ended {
                self.paused = crate::play_pause();
                self.es_paused = self.paused;
            }
            return true;
        }
        // SponsorBlock « Confirmer avec OK » : OK passe le passage (sans afficher les commandes), Retour ferme la fenêtre
        if let Some(p) = self.sb_prompt.clone() {
            if !self.ov_visible() && self.panel == 0 && self.sheet == 0 && self.seek.is_none() && self.menu.is_none() {
                if matches!(k, 23 | 66 | 96) {
                    self.sb_prompt = None;
                    self.skipped.insert(p.0);
                    if self.paused {
                        self.paused = crate::play_pause();
                    }
                    self.sb_skip_now(p.2, &p.3);
                    return true;
                }
                if matches!(k, 4 | 111) {
                    self.sb_prompt = None;
                    self.skipped.insert(p.0);
                    return true;
                }
            }
        }
        if self.panel != 0 {
            return self.key_panel(k);
        }
        if self.sheet != 0 {
            return self.key_sheet(k);
        }
        if self.reel {
            return self.key_reel(k);
        }
        let vis = self.ov_visible();
        if !vis {
            self.sg = None;
        }
        if let Some((r, c)) = self.sg {
            let n = self.sugg.len();
            let rows = n.div_ceil(3);
            match k {
                4 | 111 => self.sg = None,
                19 if r == 0 => {
                    self.sg = None;
                    self.ov_focus = PLAY;
                }
                19 => self.sg = Some((r - 1, c)),
                20 if r + 1 < rows => self.sg = Some((r + 1, c.min(n - (r + 1) * 3 - 1))),
                21 if c > 0 => self.sg = Some((r, c - 1)),
                22 if c < 2 && r * 3 + c + 1 < n => self.sg = Some((r, c + 1)),
                // droite au bout de la ligne : première vidéo de la ligne suivante (comme la grille des Abonnements)
                22 if c == 2 && (r + 1) * 3 < n => self.sg = Some((r + 1, 0)),
                23 | 66 | 96 => {
                    if let Some(id) = self.sugg.get(r * 3 + c).map(|x| x.id.clone()) {
                        self.play_next(id);
                    }
                    return true;
                }
                85 | 126 | 127 => self.paused = crate::play_pause(),
                _ => {}
            }
            // la grille reste affichée tant qu'on la parcourt
            self.ov_until = Instant::now() + Duration::from_secs(30);
            self.ov_hide = false;
            return true;
        }
        // avance rapide aux flèches : OK applique (commandes masquées, comme YouTube), Retour annule, Haut / Bas
        // annulent aussi ; gauche / droite continuent
        // rangée des chapitres (Haut quand elle est affichée) : gauche / droite passent d'un chapitre à l'autre, le
        // curseur se place au début du chapitre ; OK applique ; Retour ou Bas reviennent à l'avance rapide
        if let Some(ci) = self.chap_nav.filter(|_| self.seek_wait && self.seek.is_some()) {
            let n = self.chapters.len();
            match k {
                21 | 22 => {
                    let ni = if k == 21 { ci.saturating_sub(1) } else { (ci + 1).min(n - 1) };
                    self.chap_nav = Some(ni);
                    let at = self.seek.map_or(Instant::now(), |s| s.1);
                    self.seek = Some((self.chapters[ni].0, at));
                }
                23 | 66 | 96 => {
                    self.do_seek();
                    self.ov_until = Instant::now();
                    self.ov_hide = true;
                }
                _ => self.chap_nav = None,
            }
            return true;
        }
        if k == 19 && self.strip_shown() {
            let t = self.seek.map_or(0, |s| s.0);
            self.chap_nav = Some(self.chapters.iter().rposition(|c| c.0 <= t).unwrap_or(0));
            return true;
        }
        if self.seek_wait && self.seek.is_some() && !matches!(k, 21 | 22) {
            match k {
                23 | 66 | 96 => {
                    self.do_seek();
                    self.ov_until = Instant::now();
                    self.ov_hide = true;
                }
                _ => {
                    self.cancel_seek();
                    self.ov_focus = 0;
                    self.show_ov();
                }
            }
            return true;
        }
        match k {
            4 | 111 => {
                if vis {
                    self.ov_until = Instant::now();
                    self.ov_hide = true;
                    self.seek = None;
                } else if self.pref("vexit2") == "1" && !self.back_armed() {
                    self.back_at = Some(Instant::now());
                    self.toast("Appuyez de nouveau sur Retour pour quitter la vidéo");
                } else {
                    self.back_at = None;
                    self.stop_playing();
                }
                return true;
            }
            85 | 126 | 127 => self.paused = crate::play_pause(),
            // suivant / précédent (touches média) : chapitre suivant / précédent, sinon vidéo de la file
            87 | 88 => self.chapter_or_track(k == 87),
            89 => self.seek_key(-1),
            90 => self.seek_key(1),
            // touche OK, commandes masquées : selon le réglage
            23 | 66 | 96 if !vis && self.pref("okbtn") == "pause" => {
                self.paused = crate::play_pause();
                self.ov_hide = true;
                self.ov_until = Instant::now();
                return true;
            }
            23 | 66 | 96 if !vis && self.pref("okbtn") == "both" => {
                self.paused = crate::play_pause();
                self.ov_focus = PLAY;
            }
            21 | 22 if !vis && self.playing.as_ref().is_some_and(|p| !p.live || p.dvr > 0) => {
                self.ov_focus = 0;
                self.scrub_min = true;
                self.scrub(if k == 21 { -1 } else { 1 });
            }
            _ if !vis => self.ov_focus = PLAY,
            // barre sélectionnée : Haut va au moment fort de la vidéo (SponsorBlock)
            19 if self.ov_focus == 0 && self.sb_cfg("poi_highlight").0 => {
                if let Some(h) = self.skips.iter().find(|g| g.2 == "poi_highlight").map(|g| g.0) {
                    self.seek = Some((h, Instant::now()));
                    
                }
            }
            19 => self.ov_focus = 0,
            20 if self.ov_focus == 0 => self.ov_focus = PLAY,
            20 if !self.sugg.is_empty() => {
                self.sg = Some((0, 0));
                self.ov_until = Instant::now() + Duration::from_secs(30);
                return true;
            }
            21 | 22 if self.ov_focus == 0 => {
                self.scrub_min = true;
                self.scrub(if k == 21 { -1 } else { 1 });
            }
            21 | 22 => {
                // bouton voisin affiché (masqués dans les réglages, S'abonner sur sa propre chaîne, audio seul)
                let mut f = self.ov_focus;
                loop {
                    f = if k == 21 { f.wrapping_sub(1) } else { f + 1 };
                    if !(1..=B_AUDIO).contains(&f) {
                        break;
                    }
                    if self.btn_on(f) {
                        self.ov_focus = f;
                        break;
                    }
                }
            }
            23 | 66 | 96 => match self.ov_focus {
                B_CHAN => {
                    let ch = self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default();
                    self.chan_ret = self.playing_id.clone();
                    self.stop_playing();
                    self.open_channel(&ch);
                    return true;
                }
                B_DESC => self.open_panel(1),
                B_SUB => {
                    let ch = self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default();
                    self.toggle_sub(&ch);
                }
                B_PREV => match self.phist.pop() {
                    Some(id) => self.play(id, None),
                    None => self.adjacent(-1),
                },
                B_NEXT if self.qpos + 1 < self.queue.len() && self.playing_id.as_deref() == self.queue.get(self.qpos).map(|s| s.as_str()) => {
                    self.qpos += 1;
                    let id = self.queue[self.qpos].clone();
                    self.play_next(id);
                }
                B_NEXT => match self.sugg_auto.clone().or_else(|| self.sugg.first().map(|x| x.id.clone())) {
                    Some(id) => self.play_next(id),
                    None => self.adjacent(1),
                },
                B_LIKE => self.toggle_rate("like"),
                B_DISLIKE => self.toggle_rate("dislike"),
                // direct : affiche / masque le chat (comme l'appli TV)
                B_COMM if self.playing.as_ref().is_some_and(|p| p.live) => self.toggle_chat(),
                B_COMM => self.open_panel(2),
                B_SAVE => self.open_save(None),
                B_CC => {
                    self.sheet = 1;
                    self.sheet_i = self.cc_sel.and_then(|s| self.cc_tracks.iter().position(|t| t.0 == s)).map_or(0, |p| p + 1);
                    if let Some(id) = self.playing_id.clone() {
                        refresh_cc_list(&self.c, &id);
                    }
                }
                B_SET => {
                    // menu Paramètres du lecteur : vitesse, minuteur
                    self.sheet = 4;
                    self.sheet_i = 0;
                }
                B_AUDIO => {
                    self.audio_only = !self.audio_only;
                    self.av_manual = true;
                }
                _ => self.paused = crate::play_pause(),
            },
            _ => {}
        }
        self.show_ov();
        true
    }

    /// Avance rapide aux flèches (barre sélectionnée) : la vidéo se met en pause le temps de choisir, rien n'est
    /// appliqué avant OK (comme l'appli YouTube).
    fn scrub(&mut self, dir: i64) {
        self.seek_snap = true;
        if self.seek.is_none() {
            self.seek_wait = true;
            if !self.paused {
                self.paused = crate::play_pause();
                self.seek_pause = self.paused;
            }
        }
        self.seek_key(dir);
        // rien à chercher (direct sans retour en arrière…) : la vidéo reprend
        if self.seek.is_none() {
            self.cancel_seek();
        }
    }

    /// Lit une vidéo suggérée ; la vidéo en cours rejoint l'historique (bouton Précédente).
    /// Touches média suivant / précédent : chapitre suivant / précédent (précédent : début du chapitre en cours
    /// s'il a commencé depuis plus de 3 s, comme YouTube) ; sans chapitres, vidéo suivante / précédente de la file.
    fn chapter_or_track(&mut self, next: bool) {
        let pos = self.seek.map(|s| s.0).or_else(crate::play_pos_ms).unwrap_or(0);
        if !self.chapters.is_empty() && self.playing.as_ref().is_some_and(|p| !p.live) {
            let to = if next {
                self.chapters.iter().find(|c| c.0 > pos + 1000).map(|c| (c.0, c.1.clone()))
            } else {
                let cur = self.chapters.iter().rposition(|c| c.0 <= pos).unwrap_or(0);
                let i = if pos - self.chapters[cur].0 > 3000 || cur == 0 { cur } else { cur - 1 };
                Some((self.chapters[i].0, self.chapters[i].1.clone()))
            };
            if let Some((t, title)) = to {
                self.seek = Some((t, Instant::now()));
                self.show_ov();
                self.toast(if title.is_empty() { "Chapitre".to_owned() } else { title });
                return;
            }
        }
        let n = self.qpos as isize + if next { 1 } else { -1 };
        if let Some(id) = (n >= 0).then(|| self.queue.get(n as usize).cloned()).flatten() {
            self.qpos = n as usize;
            self.play_next(id);
        }
    }

    pub(super) fn play_next(&mut self, id: String) {
        if let Some(cur) = self.playing_id.clone() {
            if cur != id {
                self.phist.push(cur);
            }
        }
        self.sg = None;
        self.play(id, None);
    }

    // ---------- dessin ----------

    /// Vidéos suggérées, mesurées sur l'appli TV : cartes de 552 px (3 colonnes de 96 à 1824).
    /// Boutons visibles : la première rangée dépasse en bas (haut à 904) ; grille : rangée à 480, pas de 544.
    pub(super) fn draw_sugg(&self, gl: &mut Gl) {
        if self.sugg.is_empty() {
            return;
        }
        let a = gl.alpha;
        let sc = 552.0 / 720.0;
        let y0 = 904.0 - 424.0 * self.asg.v - 544.0 * self.agr.v;
        for (j, it) in self.sugg.iter().enumerate() {
            let (r, c) = (j / 3, j % 3);
            let y = y0 + 544.0 * r as f32;
            if y > 1080.0 {
                break;
            }
            // les rangées déjà passées s'effacent sous le titre
            let f = ((y - 280.0) / 200.0).clamp(0.0, 1.0);
            if f <= 0.0 {
                continue;
            }
            gl.alpha = a * f;
            let foc = self.sg == Some((r, c));
            self.draw_card(gl, it, 96.0 + 588.0 * c as f32, y, foc, sc);
        }
        gl.alpha = a;
    }

    /// Verre dépoli (comme l'appli TV) : remplissage gris semi-opaque qui atténue la vidéo derrière,
    /// liseré clair d'un pixel et reflet sur le bord haut.
    pub(super) fn glass(gl: &mut Gl, x: f32, y: f32, w: f32, h: f32, r: f32) {
        gl.rrect(x, y, w, h, r, [0.45, 0.45, 0.45, 0.40]);
        gl.ring(x, y, w, h, r, 1.0, [1.0, 1.0, 1.0, 0.07]);
        gl.rect(x + r * 0.6, y, w - r * 1.2, 1.0, [1.0, 1.0, 1.0, 0.10]);
    }

    /// Rangée de boutons du lecteur, mesurée sur l'appli YouTube TV (1920×1080) :
    /// avatar 54 px dans un cercle de 72, pastilles de 72 px de haut, lecture r=48 au centre,
    /// actions groupées dans des pastilles de verre (cases de 72 px) alignées à droite sur 1824.
    /// Bouton du lecteur affiché : pas masqué dans les réglages, S'abonner hors de sa propre chaîne, mode audio seul
    /// pour une musique ou un podcast seulement.
    pub(super) fn btn_on(&self, b: usize) -> bool {
        if b == PLAY {
            return true;
        }
        if b == B_SUB && self.info.as_ref().is_some_and(|i| i.own) {
            return false;
        }
        if b == B_AUDIO && !(self.av_kind().0 || self.av_kind().1) {
            return false;
        }
        let Some(k) = BTN_KEYS.iter().find(|x| x.0 == b).map(|x| x.1) else { return true };
        !self.pref("pbtn_off").split(',').any(|x| x == k)
    }

    pub(super) fn draw_buttons(&self, gl: &mut Gl) {
        use crate::ic;
        let (cy, f) = (789.0, self.ov_focus);
        let info = self.info.as_ref();
        let r = info.map_or("", |i| i.rating.as_str());
        // direct : « Chat en direct » (bulle pleine quand le chat est affiché) à la place des commentaires
        let live = self.playing.as_ref().is_some_and(|p| p.live);
        let comm = if live { (B_COMM, ic::CHAT_BUBBLE, self.chat_show) } else { (B_COMM, ic::CHAT, false) };
        let groups: [&[(usize, u32, bool)]; 2] = [
            &[(B_LIKE, ic::THUMB_UP, r == "like"), (B_DISLIKE, ic::THUMB_DOWN, r == "dislike"), comm, (B_SAVE, ic::BOOKMARK, false)],
            &[(B_CC, ic::CLOSED_CAPTION, false), (B_SET, ic::SETTINGS, false), (B_AUDIO, ic::MUSIC_NOTE, self.audio_only)],
        ];
        // mode audio seul : seulement pour une musique ou un podcast
        let audio_ok = self.av_kind().0 || self.av_kind().1;
        let _ = audio_ok;
        let g0: Vec<(usize, u32, bool)> = groups[0].iter().copied().filter(|b| self.btn_on(b.0)).collect();
        let g1: Vec<(usize, u32, bool)> = groups[1].iter().copied().filter(|b| self.btn_on(b.0)).collect();
        let groups: Vec<Vec<(usize, u32, bool)>> = [g0, g1].into_iter().filter(|g| !g.is_empty()).collect();
        // emplacements : (bouton, groupe, rectangle) ; groupes : 0 chaîne / description / abonnement,
        // 1 précédente / lecture / suivante, 2 et 3 les actions à droite
        let subbed = info.is_some_and(|i| i.subbed);
        let own = info.is_some_and(|i| i.own);
        let (sl, sic) = if subbed { ("Abonné", Some(ic::NOTIFICATIONS)) } else { ("S’abonner", None) };
        let wd = gl.measure("Description", 26, 1) + 72.0;
        let ws = gl.measure(sl, 26, 1) + 72.0 + if sic.is_some() { 40.0 } else { 0.0 };
        let _ = own;
        let mut slots: Vec<(usize, u64, [f32; 4])> = Vec::new();
        // à gauche : chaîne, description, abonnement, serrés (boutons masqués dans les réglages : les autres se décalent)
        let mut lx = 96.0;
        for (b, w) in [(B_CHAN, 72.0), (B_DESC, wd), (B_SUB, ws)] {
            if self.btn_on(b) {
                slots.push((b, 0, [lx, cy - 36.0, w, 72.0]));
                lx += w + 12.0;
            }
        }
        if self.btn_on(B_PREV) {
            slots.push((B_PREV, 1, [822.0, cy - 36.0, 72.0, 72.0]));
        }
        slots.push((PLAY, 1, [912.0, cy - 48.0, 96.0, 96.0]));
        if self.btn_on(B_NEXT) {
            slots.push((B_NEXT, 1, [1026.0, cy - 36.0, 72.0, 72.0]));
        }
        let mut glass_r: Vec<[f32; 4]> = Vec::new();
        let mut right = 1824.0;
        let ng = groups.len();
        for (gi, g) in groups.iter().enumerate().rev() {
            let gi = gi + 2 - ng;
            let gw = 72.0 * g.len() as f32;
            let x0 = right - gw;
            glass_r.push([x0, cy - 36.0, gw, 72.0]);
            for (k, &(b, ..)) in g.iter().enumerate() {
                slots.push((b, 2 + gi as u64, [x0 + 72.0 * k as f32, cy - 36.0, 72.0, 72.0]));
            }
            right = x0 - 12.0;
        }
        // fond de verre : boutons seuls (gauche, milieu) ou pastille par groupe (droite)
        for &(_, g, q) in &slots {
            if g < 2 {
                Self::glass(gl, q[0], q[1], q[2], q[3], q[3] / 2.0);
            }
        }
        for q in &glass_r {
            Self::glass(gl, q[0], q[1], q[2], q[3], 36.0);
        }
        // sélection blanche qui glisse d'un bouton à l'autre sur toute la rangée (taille et forme suivent)
        let hl = match slots.iter().find(|s| s.0 == f) {
            // un seul glissement pour toute la rangée (d'un groupe à l'autre aussi)
            Some(&(_, _, q)) => Some(self.gbtn.get(1, q)),
            None => {
                self.gbtn.reset();
                None
            }
        };
        if let Some(h) = hl {
            gl.rrect(h[0], h[1], h[2], h[3], h[3] / 2.0, WHITE);
        }
        // part du bouton sous la sélection : encre blanche → noire
        let ink = |q: [f32; 4]| -> Rgba {
            let Some(h) = hl else { return WHITE };
            let ix = (h[0] + h[2]).min(q[0] + q[2]) - h[0].max(q[0]);
            let iy = (h[1] + h[3]).min(q[1] + q[3]) - h[1].max(q[1]);
            let k = if iy <= 0.0 { 0.0 } else { (ix / q[2].min(h[2])).clamp(0.0, 1.0) };
            super::mix(WHITE, BLACK, k)
        };
        let at = |b: usize| slots.iter().find(|s| s.0 == b).map(|s| s.2);
        // chaîne (avatar)
        if let Some(q) = at(B_CHAN) {
            let x = q[0] + 36.0;
            match info.and_then(|i| self.avatars.get(&i.ch)) {
                Some(&t) => gl.rimage(t, x - 27.0, cy - 27.0, 54.0, 54.0, 27.0, 1.0),
                None => gl.circle(x, cy, 27.0, [0.3, 0.3, 0.3, 1.0]),
            }
        }
        // description, abonnement
        if let Some(q) = at(B_DESC) {
            gl.text("Description", q[0] + 36.0, cy + 9.0, 26, 1, ink(q), q[2]);
        }
        if let Some(q) = at(B_SUB) {
            let c = ink(q);
            let mut tx = q[0] + 36.0;
            if let Some(i) = sic {
                gl.icon(i, q[0] + 51.0, cy, 30, false, c);
                tx += 40.0;
            }
            gl.text(sl, tx, cy + 9.0, 26, 1, c, q[2]);
        }
        // précédente, lecture/pause, suivante
        for (b, icon, px) in [(B_PREV, ic::SKIP_PREVIOUS, 52), (B_NEXT, ic::SKIP_NEXT, 52), (PLAY, if self.paused { ic::PLAY_ARROW } else { ic::PAUSE }, 50)] {
            if let Some(q) = at(b) {
                gl.icon(icon, q[0] + q[2] / 2.0, cy, px, true, ink(q));
            }
        }
        // actions : j'aime, je n'aime pas, commentaires, enregistrer | sous-titres, paramètres
        for g in groups.iter() {
            for &(b, icon, on) in g.iter() {
                if let Some(q) = at(b) {
                    gl.icon(icon, q[0] + 36.0, cy, 36, on, ink(q));
                }
            }
        }
        // libellé du bouton sélectionné (infobulle)
        let label = match f {
            B_CHAN => info.map(|i| i.ch_name.clone()),
            B_LIKE => Some(info.map_or("J'aime".into(), |i| format!("J'aime • {}", count(i.likes)))),
            B_DISLIKE => Some(info.and_then(|i| i.dislikes).map_or("Je n'aime pas".into(), |d| format!("Je n'aime pas • {}", count(d)))),
            B_COMM if live => Some("Chat en direct".into()),
            B_COMM => Some("Commentaires".into()),
            B_SAVE => Some("Enregistrer".into()),
            B_CC => Some("Sous-titres".into()),
            B_SET => Some("Paramètres".into()),
            B_AUDIO => Some(if self.audio_only { "Revenir à la vidéo".into() } else { "Mode audio seul".into() }),
            B_PREV => Some("Vidéo précédente".into()),
            B_NEXT => Some("Vidéo suivante".into()),
            _ => None,
        };
        if let Some(l) = label {
            let x = at(f).map_or(960.0, |q| q[0] + q[2] / 2.0);
            let w = gl.measure(&l, 22, 1);
            let lx = (x - w / 2.0).clamp(96.0, 1824.0 - w);
            gl.text(&l, lx, 866.0, 22, 1, WHITE, 900.0);
        }
    }

    /// Encres d'une carte de la colonne de droite sous la sélection qui glisse (fondues au passage).
    fn pink(hl: Option<[f32; 4]>, q: [f32; 4]) -> (Rgba, Rgba) {
        let k = cover_k(hl, q);
        (super::mix(FOC, INK, k), super::mix(TXT, INK2, k))
    }

    /// Colonne de droite : fonds des éléments (rectangle en coordonnées de contenu, arrondi, couleur), puis la
    /// sélection qui glisse (élément `foc`, défilement `sh` ajouté). Renvoie la sélection à l'écran.
    fn pan_glide(&self, gl: &mut Gl, key: u64, els: &[([f32; 4], f32, Rgba)], foc: usize, sh: f32) -> Option<[f32; 4]> {
        for (q, r, c) in els {
            let y = q[1] + sh;
            if y < 1080.0 && y + q[3] > 0.0 {
                gl.rrect(q[0], y, q[2], q[3], *r, *c);
            }
        }
        match els.get(foc) {
            Some(&(q, r, _)) => {
                let g = self.gpan.get(key, q);
                let rad = self.gprad.get(key, [r, 0.0, 0.0, 0.0])[0];
                let g = [g[0], g[1] + sh, g[2], g[3]];
                gl.rrect(g[0], g[1], g[2], g[3], rad.min(g[3] / 2.0), FOC);
                Some(g)
            }
            None => {
                self.gpan.reset();
                self.gprad.reset();
                None
            }
        }
    }

    /// Carte de la colonne de droite ; renvoie (encre principale, encre secondaire).
    fn pcard(gl: &mut Gl, y: f32, h: f32, foc: bool) -> (Rgba, Rgba) {
        gl.rrect(PX0, y, PW, h, 13.0, if foc { FOC } else { PCARD });
        if foc { (INK, INK2) } else { (FOC, TXT) }
    }

    /// Avatar rond (image si chargée, sinon pastille avec l'initiale).
    pub(super) fn avatar(&self, gl: &mut Gl, key: &str, name: &str, x: f32, y: f32, d: f32) {
        match self.avatars.get(key) {
            Some(&t) => gl.rimage(t, x, y, d, d, d / 2.0, 1.0),
            None => {
                gl.circle(x + d / 2.0, y + d / 2.0, d / 2.0, [0.85, 0.25, 0.45, 1.0]);
                let l: String = name.trim_start_matches('@').chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                let px = (d * 0.5) as u16;
                let lw = gl.measure(&l, px, 1);
                gl.text(&l, x + d / 2.0 - lw / 2.0, y + d / 2.0 + px as f32 * 0.36, px, 1, WHITE, d);
            }
        }
    }

    /// Fiche / commentaires / description / chaîne, disposés comme l'appli TV : la vidéo se réduit dans un
    /// cadre arrondi à gauche (la SurfaceView est animée côté Java, le masque suit ici la même courbe),
    /// une colonne de cartes à droite.
    pub(super) fn draw_panel(&mut self, gl: &mut Gl, e: f32) {
        // masque : fond partout sauf le cadre de la vidéo (coins arrondis), voile noir pendant la transition
        let (fx, fy, fw, fh) = self.vbox();
        let (rx, ry, rw, rh) = self.play_rect();
        let lerp = |a: f32, b: f32| a + (b - a) * e;
        let (x, y, w, h) = (lerp(rx, fx), lerp(ry, fy), lerp(rw, fw), lerp(rh, fh));
        let r = 30.0 * e;
        let cover = self.vid_cover();
        let reel = self.reel;
        let bgc: Rgba = if reel { self.reel_flat() } else { [0.059, 0.059, 0.059, 1.0] };
        if !reel && cover > 0.0 {
            gl.rrect(x, y, w, h, r, [0.0, 0.0, 0.0, cover]);
        }
        const BGC: Rgba = [0.059, 0.059, 0.059, 1.0];
        if !reel {
        gl.rect(0.0, 0.0, gl.w, y, BGC);
        gl.rect(0.0, y + h, gl.w, gl.h - y - h, BGC);
        gl.rect(0.0, y, x, h, BGC);
        gl.rect(x + w, y, gl.w - x - w, h, BGC);
        if r > 0.5 {
            gl.ring(x - r, y - r, w + 2.0 * r, h + 2.0 * r, 2.0 * r, r, BGC);
        }
        }
        if self.panel == 0 {
            return;
        }
        gl.alpha = e;
        let sh = -self.apan.v;
        let title = self.playing.as_ref().map(|p| p.title.clone()).unwrap_or_default();
        let info = self.info.clone();
        match self.panel {
            1 | 5 => {
                // titre, compteurs, puis cartes chaîne / description / commentaires (Short : description seule)
                let short = self.panel == 5;
                let n = gl.text_wrap(&title, PTX, 72.0, 48.0, 36, 2, FOC, PTW, 2).max(1);
                let dy = (n as f32 - 2.0) * 48.0;
                let Some(i) = info else {
                    let c = skel_c();
                    gl.rrect(PTX, 176.0 + dy, PTW * 0.55, 28.0, 10.0, c);
                    for k in 0..3 {
                        gl.rrect(PTX, 240.0 + dy + 140.0 * k as f32, PTW, 112.0, 20.0, c);
                    }
                    gl.alpha = 1.0;
                    return;
                };
                let (dm, yr) = day_month(i.ts);
                // Return YouTube Dislike : « J'aime / Je n'aime pas » dans la même colonne
                let (lv, ll) = match i.dislikes {
                    Some(d) => (format!("{} / {}", count(i.likes), count(d)), "J'aime / Je n'aime pas".to_string()),
                    None => (count(i.likes), "J'aime".to_string()),
                };
                for (cx, v, l) in [(1372.0, lv, ll), (1560.0, grouped(i.views), "Vues".to_string()), (1748.0, dm, yr)] {
                    let vw = gl.measure(&v, 30, 2);
                    gl.text(&v, cx - vw / 2.0, 198.0 + dy, 30, 2, FOC, 200.0);
                    let lw = gl.measure(&l, 21, 1).min(260.0);
                    gl.text(&l, cx - lw / 2.0, 232.0 + dy, 21, 1, TXT, 260.0);
                }
                let mut cy = 276.0 + dy;
                if short {
                    // carte à la hauteur du texte (3 lignes au plus) ; vide : la phrase de l'appli TV
                    let flat = i.desc.iter().filter(|l| !l.trim().is_empty()).cloned().collect::<Vec<_>>().join(" ");
                    let flat = if flat.is_empty() { NO_DESC.to_owned() } else { flat };
                    let lines = wrap(gl, &flat, 23, 0, PTW, 3);
                    let (a, _) = Self::pcard(gl, cy, 93.0 + 33.0 * lines.len().max(1) as f32, true);
                    gl.text("Description", PTX, cy + 48.0, 24, 2, a, PTW);
                    for (k, l) in lines.iter().enumerate() {
                        gl.text(l, PTX, cy + 92.0 + 33.0 * k as f32, 23, 0, a, PTW);
                    }
                    gl.alpha = 1.0;
                    return;
                }
                // cartes chaîne / description / commentaires : fonds, puis la sélection qui glisse de l'une à l'autre
                // (hauteur comprise), encres fondues au passage
                let cards = [(cy, 102.0), (cy + 114.0, 192.0), (cy + 318.0, 156.0)];
                for &(y, h) in &cards {
                    gl.rrect(PX0, y, PW, h, 13.0, PCARD);
                }
                let hl = match cards.get(self.pfocus) {
                    Some(&(y, h)) => {
                        let g = self.gpan.get(1, [PX0, y, PW, h]);
                        gl.rrect(PX0, g[1], PW, g[3], 13.0, FOC);
                        Some(g)
                    }
                    None => {
                        self.gpan.reset();
                        None
                    }
                };
                let ink = |n: usize| {
                    let k = cover_k(hl, [PX0, cards[n].0, PW, cards[n].1]);
                    (super::mix(FOC, INK, k), super::mix(TXT, INK2, k))
                };
                // chaîne
                let (a, _) = ink(0);
                self.want_avatar(&i.ch);
                self.avatar(gl, &i.ch, &i.ch_name, PTX, cy + 25.0, 52.0);
                gl.text(&i.ch_name, 1350.0, cy + 60.0, 26, 1, a, 440.0);
                gl.icon(ic::CHEVRON_RIGHT, 1826.0, cy + 51.0, 36, false, a);
                cy += 114.0;
                // description (3 premières lignes)
                let (a, _) = ink(1);
                gl.text("Description", PTX, cy + 48.0, 24, 2, a, PTW);
                let flat = i.desc.iter().filter(|l| !l.trim().is_empty()).cloned().collect::<Vec<_>>().join(" ");
                for (k, l) in wrap(gl, &flat, 23, 0, PTW, 3).iter().enumerate() {
                    gl.text(l, PTX, cy + 92.0 + 33.0 * k as f32, 23, 0, a, PTW);
                }
                cy += 204.0;
                // commentaires : nombre + premier commentaire
                let (a, a2) = ink(2);
                let cw = gl.text("Commentaires", PTX, cy + 48.0, 24, 2, a, PTW);
                if i.comments > 0 {
                    gl.text(&count(i.comments), PTX + cw + 12.0, cy + 48.0, 24, 0, a, 200.0);
                }
                if let Some(c) = self.comments.first().cloned() {
                    self.want_img(&c.img);
                    self.avatar(gl, &c.img, &c.author, PTX, cy + 72.0, 52.0);
                    let s = format!("{} • {}", c.author, c.text);
                    for (k, l) in wrap(gl, &s, 23, 0, 492.0, 2).iter().enumerate() {
                        gl.text(l, 1350.0, cy + 92.0 + 33.0 * k as f32, 23, 0, if k == 0 { a } else { a }, 492.0);
                    }
                } else {
                    if self.cload {
                        let c = skel_c();
                        gl.rrect(PTX, cy + 72.0, 52.0, 52.0, 26.0, c);
                        gl.rrect(PTX + 70.0, cy + 78.0, PTW - 70.0, 22.0, 10.0, c);
                        gl.rrect(PTX + 70.0, cy + 110.0, (PTW - 70.0) * 0.6, 22.0, 10.0, c);
                    } else {
                        gl.text("Aucun commentaire", PTX, cy + 100.0, 23, 0, a2, PTW);
                    }
                }
            }
            2 => {
                if self.cwrap.len() != self.comments.len() {
                    self.cwrap = self.comments.clone().iter().map(|c| wrap(gl, &c.text, 23, 0, PTW, 6)).collect();
                }
                // hauteur d'une carte : auteur +58, texte +114 (33 px/ligne), actions +52, bas +27
                let hgt = |n: usize| 193.0 + 33.0 * (n.max(1) - 1) as f32;
                if self.comments.is_empty() {
                    if self.cload {
                        // chargement : cartes de commentaires (2 lignes) sous la carte « Commenter », à leur place
                        // (la carte « Commenter », plus basse, est dessinée tout de suite, en haut)
                        let c = skel_c();
                        for k in 0..4 {
                            let y = 228.0 + (hgt(2) + 14.0) * k as f32;
                            gl.rrect(PX0, y, PW, hgt(2), 13.0, c);
                        }
                    } else {
                        gl.text("Aucun commentaire", PX0, 280.0, 26, 0, TXT, PW);
                    }
                }
                let off = 1;
                let first = 228.0;
                let mut top = first;
                let (mut ftop, mut fbot) = if self.pfocus == 0 { (120.0, 215.0) } else { (0.0, 0.0) };
                for (k, l) in self.cwrap.iter().enumerate() {
                    if k + off == self.pfocus {
                        (ftop, fbot) = (top, top + hgt(l.len()));
                    }
                    top += hgt(l.len()) + 14.0;
                }
                // la carte sélectionnée reste entière à l'écran
                let cur = self.apan.to;
                let to = if fbot - cur > 1060.0 { fbot - 1060.0 } else if ftop - cur < 120.0 { (ftop - 120.0).max(0.0) } else { cur };
                self.apan.set(to);
                // fonds des cartes (« Commenter » puis les commentaires), sélection qui glisse, puis contenus
                let mut els = vec![([PX0, 120.0, PW, 95.0], 13.0, PCARD)];
                let mut t = first;
                for l in &self.cwrap {
                    els.push(([PX0, t, PW, hgt(l.len())], 13.0, PCARD));
                    t += hgt(l.len()) + 14.0;
                }
                let hl = self.pan_glide(gl, 20, &els, self.pfocus, sh);
                {
                    let (a, _) = Self::pink(hl, [PX0, 120.0 + sh, PW, 95.0]);
                    if let Some(me) = self.me.clone() {
                        self.want_avatar(&me.0);
                        self.avatar(gl, &me.0, &me.1, PTX, 120.0 + sh + 20.0, 54.0);
                        // dictée en cours : ce qui est entendu, sinon l'invitation
                        let t = if self.vlisten && self.vfor >= 1 {
                            if self.vtext.is_empty() { "Parlez, je vous écoute…".to_owned() } else { self.vtext.clone() }
                        } else {
                            format!("Commenter en tant que {}", me.1)
                        };
                        gl.text(&t, 1350.0, 120.0 + sh + 57.0, 26, 0, a, 420.0);
                    }
                    let mic = self.vlisten && self.vfor >= 1;
                    gl.icon(if mic { ic::MIC } else { ic::ADD_COMMENT }, 1823.0, 120.0 + sh + 47.0, 36, mic, a);
                }
                let mut top = first + sh;
                for k in 0..self.comments.len() {
                    let c = self.comments[k].clone();
                    let lines = self.cwrap[k].clone();
                    let hh = hgt(lines.len());
                    if top > 1080.0 {
                        break;
                    }
                    if top + hh > 0.0 {
                        let (a, a2) = Self::pink(hl, [PX0, top, PW, hh]);
                        self.want_img(&c.img);
                        self.avatar(gl, &c.img, &c.author, PTX, top + 24.0, 52.0);
                        gl.text(&format!("{} • {}", c.author, super::age(c.ts)), 1356.0, top + 58.0, 24, 1, a2, 486.0);
                        for (j, l) in lines.iter().enumerate() {
                            gl.text(l, PTX, top + 114.0 + 33.0 * j as f32, 23, 0, a, PTW);
                        }
                        let ab = top + 114.0 + 33.0 * (lines.len().max(1) - 1) as f32 + 52.0;
                        // avis donné : pouce plein (comme l'appli), compté dans les J'aime
                        let vote = self.cm_vote.get(&c.id).copied().unwrap_or(0);
                        gl.icon(ic::THUMB_UP, 1290.0, ab - 8.0, 26, vote == 1, a2);
                        let mut ax = 1306.0 + gl.text(&count(c.likes + (vote == 1) as u64), 1306.0, ab, 21, 0, a2, 120.0) + 28.0;
                        if vote == -1 {
                            gl.icon(ic::THUMB_DOWN, ax + 12.0, ab - 8.0, 26, true, a2);
                            ax += 52.0;
                        }
                        if c.replies > 0 {
                            gl.icon(ic::CHAT, ax + 12.0, ab - 7.0, 26, false, a2);
                            ax += 28.0;
                            gl.text(&count(c.replies), ax, ab, 21, 0, a2, 120.0);
                        }
                    }
                    top += hh + 14.0;
                }
                // en-tête fixe : les cartes passent dessous en défilant
                gl.rect(PX0 - 24.0, 0.0, 1920.0 - PX0 + 24.0, 108.0, bgc);
                let hw = gl.text("Commentaires", PX0, 72.0, 36, 2, FOC, 600.0);
                if let Some(i) = &info {
                    if i.comments > 0 {
                        gl.text(&count(i.comments), PX0 + hw + 14.0, 72.0, 36, 0, FOC, 300.0);
                    }
                }
            }
            7 => {
                let Some(c) = self.comments.get(self.copen).cloned() else {
                    gl.alpha = 1.0;
                    return;
                };
                if self.cowrap.is_empty() {
                    self.cowrap = wrap(gl, &c.text, 23, 0, 512.0, usize::MAX);
                }
                if self.crwrap.len() != self.creplies.len() {
                    self.crwrap = self.creplies.clone().iter().map(|x| wrap(gl, &x.text, 23, 0, PTW, 4)).collect();
                }
                let hgt = |n: usize| 193.0 + 33.0 * (n.max(1) - 1) as f32;
                // défilement : la case « Répondre » ou la réponse sélectionnée reste à l'écran
                let (ftop, fbot) = match self.pfocus {
                    0..=3 => (0.0, 700.0),
                    4 => (738.0, 833.0),
                    f => {
                        let mut t = 846.0;
                        for l in self.crwrap.iter().take(f - 5) {
                            t += hgt(l.len()) + 14.0;
                        }
                        (t, t + self.crwrap.get(f - 5).map_or(193.0, |l| hgt(l.len())))
                    }
                };
                let cur = self.apan.to;
                let to = if fbot - cur > 1060.0 { fbot - 1060.0 } else if ftop - cur < 120.0 { (ftop - 120.0).max(0.0) } else { cur };
                self.apan.set(if self.pfocus <= 3 { 0.0 } else { to });
                // auteur
                self.want_img(&c.img);
                self.avatar(gl, &c.img, &c.author, PTX, 145.0 + sh, 54.0);
                let aw = gl.text(&c.author, 1356.0, 180.0 + sh, 24, 1, TXT, 300.0);
                gl.text(&format!(" • {}", super::age(c.ts)), 1356.0 + aw, 180.0 + sh, 24, 0, TXT, 260.0);
                // texte : 12 lignes visibles, barre de défilement s'il est plus long
                let total = self.cowrap.len();
                for (j, l) in self.cowrap.iter().skip(self.pscroll).take(12).enumerate() {
                    gl.text(l, PTX, 234.0 + 33.0 * j as f32 + sh, 23, 0, FOC, 540.0);
                }
                if total > 12 {
                    let (ty, th) = (210.0 + sh, 395.0);
                    gl.rrect(1825.0, ty, 13.0, th, 6.5, [1.0, 1.0, 1.0, 0.15]);
                    let kh = (th * 12.0 / total as f32).max(40.0);
                    let ky = ty + (th - kh) * self.pscroll as f32 / (total - 12) as f32;
                    gl.rrect(1825.0, ky, 13.0, kh, 6.5, if self.pfocus == 0 { FOC } else { [0.75, 0.75, 0.75, 1.0] });
                }
                // fonds : J'aime, Je n'aime pas, Signaler (ronds), « Répondre », réponses ; sélection qui glisse
                // de l'un à l'autre (taille et arrondi suivent)
                const BTN: [(f32, u32); 3] = [(1296.0, ic::THUMB_UP), (1380.0, ic::THUMB_DOWN), (1464.0, ic::FLAG)];
                let mut els = vec![([0.0, -999.0, 0.0, 0.0], 0.0, [0.0; 4])];
                for (x, _) in BTN {
                    els.push(([x - 36.0, 630.0, 72.0, 72.0], 36.0, [1.0, 1.0, 1.0, 0.1]));
                }
                els.push(([PX0, 738.0, PW, 95.0], 13.0, PCARD));
                let mut t = 846.0;
                for (j, _) in self.creplies.iter().enumerate() {
                    let h = hgt(self.crwrap.get(j).map_or(1, |l| l.len()));
                    els.push(([PX0, t, PW, h], 13.0, PCARD));
                    t += h + 14.0;
                }
                let hl = if self.pfocus == 0 {
                    self.gpan.reset();
                    self.gprad.reset();
                    self.pan_glide(gl, 70, &els[1..], usize::MAX, sh)
                } else {
                    self.pan_glide(gl, 70 + self.copen as u64 * 8, &els, self.pfocus, sh)
                };
                // J'aime, Je n'aime pas, Signaler
                let vote = self.cm_vote.get(&c.id).copied().unwrap_or(0);
                for (b, (x, icon)) in BTN.iter().enumerate() {
                    let on = (b == 0 && vote == 1) || (b == 1 && vote == -1);
                    gl.icon(*icon, *x, 666.0 + sh, 36, on, super::mix(FOC, BLACK, cover_k(hl, [x - 36.0, 630.0 + sh, 72.0, 72.0])));
                }
                // Répondre en tant que …
                let (a, _) = Self::pink(hl, [PX0, 738.0 + sh, PW, 95.0]);
                if let Some(me) = self.me.clone() {
                    self.want_avatar(&me.0);
                    self.avatar(gl, &me.0, &me.1, PTX, 738.0 + sh + 20.0, 54.0);
                    gl.text(&format!("Répondre en tant que {}", me.1), 1350.0, 738.0 + sh + 57.0, 26, 0, a, 420.0);
                }
                gl.icon(ic::ADD_COMMENT, 1823.0, 738.0 + sh + 47.0, 36, false, a);
                // réponses
                let mut top = 846.0 + sh;
                if self.creplies.is_empty() && c.replies > 0 {
                    let s = skel_c();
                    for k in 0..2 {
                        gl.rrect(PTX, top + 10.0 + 150.0 * k as f32, PTW, 130.0, 20.0, s);
                    }
                }
                for (j, x) in self.creplies.clone().iter().enumerate() {
                    let lines = self.crwrap.get(j).cloned().unwrap_or_default();
                    let hh = hgt(lines.len());
                    if top > 1080.0 {
                        break;
                    }
                    if top + hh > 0.0 {
                        let (a, a2) = Self::pink(hl, [PX0, top, PW, hh]);
                        self.want_img(&x.img);
                        self.avatar(gl, &x.img, &x.author, PTX, top + 24.0, 52.0);
                        gl.text(&format!("{} • {}", x.author, super::age(x.ts)), 1356.0, top + 58.0, 24, 1, a2, 486.0);
                        for (i, l) in lines.iter().enumerate() {
                            gl.text(l, PTX, top + 114.0 + 33.0 * i as f32, 23, 0, a, PTW);
                        }
                        let ab = top + 114.0 + 33.0 * (lines.len().max(1) - 1) as f32 + 52.0;
                        let vote = self.cm_vote.get(&x.id).copied().unwrap_or(0);
                        gl.icon(ic::THUMB_UP, 1290.0, ab - 8.0, 26, vote == 1, a2);
                        let w = gl.text(&count(x.likes + (vote == 1) as u64), 1306.0, ab, 21, 0, a2, 120.0);
                        if vote == -1 {
                            gl.icon(ic::THUMB_DOWN, 1306.0 + w + 40.0, ab - 8.0, 26, true, a2);
                        }
                    }
                    top += hh + 14.0;
                }
                gl.rect(PX0 - 24.0, 0.0, 1920.0 - PX0 + 24.0, 108.0, bgc);
                gl.text("Réponses", PX0, 72.0, 36, 2, FOC, 600.0);
            }
            3 => {
                gl.text("Description", PX0, 72.0, 36, 2, FOC, PW);
                let Some(i) = info else {
                    gl.alpha = 1.0;
                    return;
                };
                if self.desc_wrap.is_empty() && i.desc.iter().all(|l| l.trim().is_empty()) {
                    self.desc_wrap.push(NO_DESC.to_owned());
                }
                if self.desc_wrap.is_empty() {
                    for l in &i.desc {
                        if l.trim().is_empty() {
                            self.desc_wrap.push(String::new());
                        } else {
                            self.desc_wrap.extend(wrap(gl, l, 23, 0, PTW, usize::MAX));
                        }
                    }
                }
                // Shorts (appli TV) : texte seul sous le titre, sans carte (mesuré : x 1255, 1re ligne à 146)
                let (tx, mut ly) = if reel { (1255.0, 146.0) } else { (PTX, 168.0) };
                if !reel {
                    gl.rrect(PX0, 120.0, PW, 924.0, 13.0, PCARD);
                }
                for l in self.desc_wrap.iter().skip(self.pscroll) {
                    if ly > 1020.0 {
                        break;
                    }
                    gl.text(l, tx, ly, 23, 0, FOC, PTW + 23.0);
                    ly += 33.0;
                }
            }
            _ => {
                // chaîne : grand avatar, nom, @identifiant • abonnés, puis S'abonner / Accéder à la chaîne
                let Some(i) = info else {
                    gl.alpha = 1.0;
                    return;
                };
                self.avatar(gl, &i.ch, &i.ch_name, 1390.0, 36.0, 340.0);
                let nw = gl.measure(&i.ch_name, 34, 2);
                gl.text(&i.ch_name, 1560.0 - nw / 2.0, 436.0, 34, 2, FOC, PW);
                let line = [i.handle.clone(), format!("{} d'abonnés", count(i.subs))].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
                let lw = gl.measure(&line, 27, 0).min(PW);
                gl.text(&line, 1560.0 - lw / 2.0, 492.0, 27, 0, TXT, PW);
                let els = [([PX0, 540.0, PW, 96.0], 13.0, PCARD), ([PX0, 648.0, PW, 96.0], 13.0, PCARD)];
                let hl = self.pan_glide(gl, 30, &els, self.pfocus, 0.0);
                let (a, _) = Self::pink(hl, els[0].0);
                gl.text(if i.subbed { "Abonné" } else { "S'abonner" }, PTX, 598.0, 26, 1, a, PTW);
                if i.subbed {
                    gl.icon(ic::NOTIFICATIONS, 1826.0, 588.0, 36, false, a);
                }
                let (a, _) = Self::pink(hl, els[1].0);
                gl.text("Accéder à la chaîne", PTX, 706.0, 26, 1, a, PTW);
            }
        }
        gl.alpha = 1.0;
        let _ = DIM;
    }

    pub(super) fn want_img(&mut self, u: &str) {
        if !u.is_empty() && !self.avatars.contains_key(u) && self.avatar_asked.insert(u.to_owned()) {
            fetch_img(&self.c, u);
        }
    }

    /// Affiche le contenu de l'entrée sélectionnée dans la liste (Tous ou une chaîne).
    pub(super) fn select_sub(&mut self) {
        let Some(e) = self.spage.as_ref().and_then(|p| p.list.get(self.sli)).cloned() else { return };
        if self.ssel == self.sli && !self.srows.is_empty() {
            return;
        }
        self.ssel = self.sli;
        let sin = self.sin;
        if e.kind == 0 {
            self.srows = self.spage.as_ref().map(|p| p.all.clone()).unwrap_or_default();
        } else if let Some(r) = self.stabs.get(&e.tok) {
            self.srows = r.clone();
        } else {
            self.srows.clear();
            fetch_subtab(&self.c, &e.tok);
        }
        self.reset_focus();
        self.sin = sin;
    }

    /// Sous-écran de recherche des Abonnements : la colonne ne garde que les chaînes dont le nom contient `sub_q`
    /// (vide : retour à la page, liste complète). La première chaîne trouvée est sélectionnée et affichée.
    pub(super) fn apply_sub_filter(&mut self, _pick: bool) {
        let Some(full) = self.sub_full.take().or_else(|| self.spage.as_ref().map(|p| p.list.clone())) else { return };
        let w: Vec<String> = norm_q(&self.sub_q).split_whitespace().map(str::to_owned).collect();
        let mut seen = std::collections::HashSet::new();
        let hits: Vec<SubEntry> = if w.is_empty() {
            vec![]
        } else {
            full.iter().filter(|e| e.kind == 1 && w.iter().all(|x| norm_q(&e.title).contains(x.as_str())) && seen.insert(e.tok.clone())).cloned().collect()
        };
        if !self.sub_q.is_empty() && hits.is_empty() {
            self.toast("Aucune chaîne trouvée");
            self.sub_q.clear();
        }
        let Some(p) = self.spage.as_mut() else { return };
        if self.sub_q.is_empty() {
            p.list = full;
        } else {
            p.list = hits;
            self.sub_full = Some(full);
        }
        self.sli = 0;
        self.ssel = usize::MAX;
        self.sin = true;
        self.sub_bar = false;
        self.sub_back = false;
        self.sub_hdr = false;
        self.rail = false;
        self.select_sub();
    }

    /// Rangée en grille de 3 de la page Abonnements (sans titre, pas de Shorts) : la sélection se déplace, les
    /// cartes ne défilent pas ; droite au bout passe à la rangée suivante.
    fn sub_grid(&self, r: usize) -> bool {
        self.srows.get(r).is_some_and(|x| x.title.is_empty() && !x.items.iter().all(|i| i.short))
    }

    /// Page Abonnements : la liste à gauche (Tous, chaînes récentes, A-Z), le contenu à droite (la liste se
    /// masque dès qu'on y entre, appli TV). Recherche d'une chaîne : sous-écran, mêmes colonnes, flèche retour.
    pub(super) fn key_subs(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        let n = self.spage.as_ref().map_or(0, |p| p.list.len());
        let subscr = !self.sub_q.is_empty();
        self.focus_at = Instant::now();
        // sous-écran : flèche retour (comme Retour)
        if self.sub_back {
            match k {
                22 => self.sub_back = false,
                _ if ok || k == 4 || k == 111 => {
                    self.sub_q.clear();
                    self.apply_sub_filter(true);
                }
                _ => {}
            }
            return true;
        }
        // micro et barre « Rechercher une chaîne » : OK ouvre la recherche (le micro : recherche vocale)
        if self.sub_bar {
            match k {
                20 => self.sub_bar = false,
                21 if !self.sub_mic => self.sub_mic = true,
                22 => self.sub_mic = false,
                21 | 4 | 111 => {
                    self.sub_bar = false;
                    self.rail = true;
                    self.ri = super::R_SUBS;
                }
                _ if ok => {
                    let mic = self.sub_mic;
                    self.sub_bar = false;
                    self.search_back = Some((self.tab, self.r, self.cols.clone()));
                    self.open_search();
                    self.sscope = "subs";
                    self.sq.clear();
                    self.sres.clear();
                    self.ssug.clear();
                    if mic {
                        self.start_voice();
                    }
                }
                _ => {}
            }
            return true;
        }
        // bouton « Accéder à la chaîne »
        if self.sub_hdr {
            match k {
                20 => self.sub_hdr = false,
                21 | 4 | 111 => {
                    self.sub_hdr = false;
                    self.sin = true;
                }
                _ if ok => {
                    let uc = self.spage.as_ref().and_then(|p| p.list.get(self.ssel)).and_then(|e| self.shead.get(&e.tok)).map(|h| h.0.clone());
                    if let Some(uc) = uc {
                        self.sub_hdr = false;
                        self.open_channel(&uc);
                    }
                }
                _ => {}
            }
            return true;
        }
        if self.sin {
            let kind = |s: &Self, i: usize| s.spage.as_ref().map_or(2, |p| p.list[i].kind);
            match k {
                19 | 20 => {
                    let mut i = self.sli as isize;
                    loop {
                        i += if k == 19 { -1 } else { 1 };
                        if i < 0 {
                            self.sub_bar = !subscr;
                            self.sub_mic = true;
                            break;
                        }
                        if i as usize >= n {
                            break;
                        }
                        if kind(self, i as usize) != 2 {
                            self.sli = i as usize;
                            self.spend = true;
                            break;
                        }
                    }
                }
                // sous-écran : Retour en sort (page complète), gauche va sur la flèche
                4 | 111 if subscr => {
                    self.sub_q.clear();
                    self.apply_sub_filter(true);
                }
                21 if subscr => self.sub_back = true,
                21 | 4 | 111 => {
                    self.rail = true;
                    self.ri = super::R_SUBS;
                }
                _ if k == 22 || ok => {
                    if self.spend || ok {
                        self.spend = false;
                        self.select_sub();
                    }
                    if !self.srows.is_empty() {
                        self.sin = false;
                    }
                }
                _ => {}
            }
            return true;
        }
        let rows = self.srows.len();
        let c = self.cols.get(self.r).copied().unwrap_or(0);
        let len = self.srows.get(self.r).map_or(0, |r| r.items.len());
        let grid = self.sub_grid(self.r);
        match k {
            4 | 111 => self.sin = true,
            21 if c == 0 => self.sin = true,
            21 => self.cols[self.r] = c - 1,
            22 if c + 1 < len => self.cols[self.r] = c + 1,
            // grille : droite au bout de la rangée passe au début de la suivante
            22 if grid && self.r + 1 < rows && self.sub_grid(self.r + 1) => {
                self.r += 1;
                self.cols[self.r] = 0;
            }
            19 | 20 => {
                let to = if k == 19 { self.r.checked_sub(1) } else { Some(self.r + 1).filter(|&x| x < rows) };
                match to {
                    Some(t) => {
                        // grille → grille : même colonne ; rangée qui défile → grille : première carte
                        if self.sub_grid(t) {
                            let tl = self.srows[t].items.len();
                            self.cols[t] = if grid { c.min(tl.saturating_sub(1)) } else { 0 };
                        }
                        self.r = t;
                    }
                    // haut depuis la première rangée d'une chaîne : « Accéder à la chaîne »
                    None if k == 19 => {
                        let has = self.spage.as_ref().and_then(|p| p.list.get(self.ssel)).is_some_and(|e| e.kind == 1 && self.shead.contains_key(&e.tok));
                        self.sub_hdr = has;
                    }
                    None => {}
                }
            }
            _ if ok => {
                if self.cur().is_some_and(|x| x.short) {
                    self.open_reel_from_row();
                } else if let Some(id) = self.cur().map(|x| x.id.clone()) {
                    self.play(id, Some((self.r, c)));
                }
            }
            _ => {}
        }
        true
    }

    /// Page Abonnements, mesurée sur l'appli TV : titre gras 45, liste (pastille « Tous » 420×78, avatars 54,
    /// noms Medium 30, point bleu des nouveautés, intertitre « A-Z »), trait vertical à 589, contenu à 620
    /// (cartes 528 px, Shorts verticaux, rangées sans titre en grille de 3).
    pub(super) fn draw_subs(&mut self, gl: &mut Gl, sx: f32) {
        const BGC: Rgba = [0.059, 0.059, 0.059, 1.0];
        const SB: Rgba = [0.153, 0.153, 0.153, 1.0];
        let Some(p) = self.spage.clone() else { return };
        let subscr = !self.sub_q.is_empty();
        // liste repoussée à gauche quand on entre dans le contenu (appli TV) ; contenu de 620 à 156
        let h = self.asl.v;
        let dx = -464.0 * h;
        // liste : défilement pour garder l'entrée sélectionnée visible
        let fy = sl_y(&p.list, self.sli);
        let to = (fy - 760.0).max(0.0);
        self.alist.set(to);
        let off = self.alist.v;
        // contenu
        let rows = self.srows.clone();
        let pitch = |r: &Row| if r.items.iter().all(|x| x.short) { 740.0 } else { 592.0 };
        let ry = self.ay.v.max(0.0);
        let base = (ry.floor() as usize).min(rows.len().saturating_sub(1));
        let cum = |i: usize| rows[..i].iter().map(pitch).sum::<f32>();
        let scroll = if rows.is_empty() { 0.0 } else { cum(base) + (ry - base as f32) * pitch(&rows[base]) };
        let x0 = 620.0 + sx + dx;
        if rows.is_empty() {
            self.draw_skeleton(gl, x0, 216.0, 528.0 / 720.0, 2);
        }
        for (r, row) in rows.iter().enumerate() {
            let ty = 216.0 + cum(r) - scroll;
            if ty > 1100.0 {
                break;
            }
            if ty < -800.0 {
                continue;
            }
            let foc_row = !self.sin && !self.sub_hdr && r == self.r;
            let tc = if foc_row { FOC } else { [0.87, 0.87, 0.87, 1.0] };
            if row.title == "Shorts" {
                // rangée de Shorts d'une chaîne : logo Shorts devant le titre (appli TV)
                gl.icon(ic::SHORTS, x0 + 27.0, ty - 10.0, 30, false, tc);
                gl.text(&row.title, x0 + 56.0, ty, 30, 1, tc, 1200.0);
            } else if !row.title.is_empty() {
                gl.text(&row.title, x0, ty, 30, 1, tc, 1200.0);
            }
            // première rangée sans titre (chaîne choisie) : cartes remontées de 32 px (appli TV, mesuré)
            let ty = if r == 0 && row.title.is_empty() { ty - 32.0 } else { ty };
            // grille de 3 : la sélection se déplace, les cartes restent ; sinon la rangée défile
            let grid = self.sub_grid(r);
            let cf = if grid { 0.0 } else { self.ax.get(r).map_or(0.0, |x| x.v) };
            let c = self.cols.get(r).copied().unwrap_or(0);
            for (j, it) in row.items.iter().enumerate() {
                let step = if it.short { 342.0 } else { 564.0 };
                let x = x0 + (j as f32 - cf) * step;
                if x < 100.0 - step {
                    continue;
                }
                if x > 1920.0 {
                    break;
                }
                let foc = foc_row && j == c;
                if it.short {
                    self.draw_short(gl, it, x, ty + 38.0, foc);
                } else {
                    self.draw_card(gl, it, x, ty + 38.0, foc, 528.0 / 720.0);
                }
            }
        }
        // colonne de gauche par-dessus le contenu qui défile (repoussée à gauche avec la liste)
        gl.rect(0.0, 0.0, (600.0 + sx + dx).max(0.0), gl.h, BGC);
        gl.rect(0.0, 0.0, gl.w, 166.0, BGC);
        let cur = p.list.get(self.ssel).cloned();
        // en-tête : « Abonnements » (liste affichée) ; liste masquée : « Tous les abonnements », ou la chaîne
        // (avatar, nom, @identifiant, « Accéder à la chaîne »)
        let a0 = gl.alpha;
        if h < 1.0 {
            gl.alpha = a0 * (1.0 - h);
            if subscr {
                let w = gl.text("Abonnements", 174.0 + sx, 119.0, 45, 2, [0.67, 0.67, 0.67, 1.0], 900.0);
                gl.icon(ic::CHEVRON_RIGHT, 174.0 + sx + w + 30.0, 103.0, 48, false, [0.67, 0.67, 0.67, 1.0]);
                gl.text(&format!("« {} »", self.sub_q), 174.0 + sx + w + 62.0, 119.0, 45, 2, FOC, 1100.0);
            } else {
                gl.text("Abonnements", 174.0 + sx, 119.0, 45, 2, FOC, 900.0);
                // micro et barre « Rechercher une chaîne » en haut du contenu ; la sélection glisse de l'un à l'autre
                let (mr, br) = ([620.0 + sx, 66.0, 72.0, 72.0], [710.0 + sx, 66.0, 630.0, 72.0]);
                gl.circle(mr[0] + 36.0, 102.0, 36.0, SB);
                gl.rrect(br[0], 66.0, br[2], 72.0, 36.0, SB);
                let btn = (self.sub_bar && !self.rail).then(|| (if self.sub_mic { mr } else { br }, 36.0));
                let hl = self.top_glide(gl, 3, btn);
                gl.icon(ic::MIC, mr[0] + 36.0, 101.0, 42, false, super::mix(FOC, BLACK, cover_k(hl, mr)));
                let kb = cover_k(hl, br);
                gl.icon(ic::SEARCH, br[0] + 44.0, 102.0, 36, false, super::mix(FOC, BLACK, kb));
                let lab = if self.sub_bar && self.sub_mic { "Recherche vocale" } else { "Rechercher une chaîne" };
                gl.text(lab, br[0] + 80.0, 114.0, 36, 2, super::mix([0.6, 0.6, 0.6, 1.0], BLACK, kb), 520.0);
            }
        }
        if h > 0.0 {
            gl.alpha = a0 * h;
            match cur.as_ref().filter(|e| e.kind == 1) {
                Some(e) => {
                    self.want_small(&e.thumb);
                    match self.avatars.get(&e.thumb) {
                        Some(&t) => gl.rimage(t, 156.0, 75.0, 72.0, 72.0, 36.0, gl.alpha),
                        None => gl.circle(192.0, 111.0, 36.0, [0.25, 0.25, 0.25, 1.0]),
                    }
                    let hd = self.shead.get(&e.tok).cloned();
                    let at = hd.as_ref().map_or("", |x| x.1.as_str());
                    gl.text(&e.title, 253.0, if at.is_empty() { 122.0 } else { 106.0 }, 30, 1, FOC, 1100.0);
                    if !at.is_empty() {
                        gl.text(at, 253.0, 140.0, 22, 0, [0.67, 0.67, 0.67, 1.0], 1100.0);
                    }
                    if hd.is_some() {
                        let l = "Accéder à la chaîne";
                        let w = gl.measure(l, 26, 1) + 72.0;
                        let bx = 1812.0 - w;
                        let f = self.sub_hdr;
                        gl.rrect(bx, 66.0, w, 72.0, 36.0, if f { FOC } else { SB });
                        gl.text(l, bx + 36.0, 112.0, 26, 1, if f { BLACK } else { FOC }, w);
                    }
                }
                None => {
                    gl.text("Tous les abonnements", 156.0, 106.0, 30, 1, FOC, 1100.0);
                }
            }
        }
        gl.alpha = a0;
        gl.rect(588.0 + sx + dx, 192.0, 3.0, gl.h - 192.0, [0.16, 0.16, 0.16, 1.0]);
        if h < 1.0 {
            gl.alpha = a0 * (1.0 - h);
            // sélection blanche qui glisse d'une chaîne à l'autre
            let lr = |i: usize| [147.0 + sx + dx, sl_y(&p.list, i) - off - 39.0, 420.0, 78.0];
            let hl = if self.sin && !self.sub_bar && !self.sub_back && !self.rail && self.sli < p.list.len() {
                // seule la hauteur glisse : la position horizontale suit le menu et la liste sans retard
                let r = lr(self.sli);
                let g = self.gsubl.get(1, [0.0, r[1], r[2], r[3]]);
                let g = [r[0], g[1], g[2], g[3]];
                gl.rrect(g[0], g[1], g[2], g[3], 20.0, FOC);
                Some(g)
            } else {
                self.gsubl.reset();
                None
            };
            for (i, e) in p.list.iter().enumerate() {
                let y = sl_y(&p.list, i) - off;
                if y < 150.0 {
                    continue;
                }
                if y > 1120.0 {
                    break;
                }
                let lx = sx + dx;
                if e.kind == 2 {
                    gl.text(&e.title, 164.0 + lx, y + 8.0, 26, 1, TXT, 400.0);
                    continue;
                }
                let kf = cover_k(hl, lr(i));
                let foc = kf > 0.5;
                // entrée affichée : fond gris aussi quand le menu de gauche est ouvert
                let shown = (!self.sin || self.rail || self.sub_back) && i == self.ssel;
                if shown {
                    gl.rrect(147.0 + lx, y - 39.0, 420.0, 78.0, 20.0, [1.0, 1.0, 1.0, 0.1]);
                }
                let col = super::mix(FOC, BLACK, kf);
                if e.kind == 0 {
                    gl.icon(ic::PLAYLIST_PLAY, 192.0 + lx, y, 40, false, col);
                } else {
                    self.want_small(&e.thumb);
                    match self.avatars.get(&e.thumb) {
                        Some(&t) => gl.rimage(t, 165.0 + lx, y - 27.0, 54.0, 54.0, 27.0, gl.alpha),
                        None => gl.circle(192.0 + lx, y, 27.0, [0.25, 0.25, 0.25, 1.0]),
                    }
                    if e.new {
                        gl.circle(209.5 + lx, y + 20.5, 8.5, if foc { FOC } else { BGC });
                        gl.circle(209.5 + lx, y + 20.5, 6.5, [0.24, 0.6, 0.96, 1.0]);
                    }
                }
                gl.text(&e.title, 238.0 + lx, y + 11.0, 30, 1, col, 320.0);
            }
            gl.alpha = a0;
        }
        // sous-écran de recherche : flèche retour à gauche (pas de menu)
        if subscr {
            if self.sub_back {
                gl.circle(78.0, 540.0, 36.0, FOC);
                gl.icon(ic::ARROW_BACK, 78.0, 540.0, 36, false, BLACK);
            } else {
                gl.circle(78.0, 540.0, 36.0, SB);
                gl.icon(ic::ARROW_BACK, 78.0, 540.0, 36, false, FOC);
            }
        }
    }

    pub(super) fn want_pl_thumb(&mut self, u: &str) {
        if !u.is_empty() && !self.avatars.contains_key(u) && self.avatar_asked.insert(u.to_owned()) {
            fetch_pl_thumb(&self.c, u);
        }
    }

    /// « Enregistrer la vidéo » (appli TV) : panneau de droite, « À regarder plus tard » puis les playlists.
    pub(super) fn open_save(&mut self, back: Option<usize>) {
        let id = self.playing_id.clone().unwrap_or_default();
        self.spls_for = id.clone();
        self.spls.clear();
        self.spls_th.clear();
        self.sheet_back = back;
        self.sheet = 12;
        self.sheet_i = 0;
        fetch_pls(&self.c, &id);
    }

    /// Fenêtre « Appuyez sur OK pour passer » (SponsorBlock), en haut à gauche : carte sombre translucide au fin
    /// liseré, qui entre en glissant ; tuile de la couleur de la catégorie avec l'icône « passer », nom de la catégorie
    /// en petites capitales, « Appuyez sur [OK] pour passer » (touche OK dessinée comme sur la télécommande),
    /// secondes restantes, et en bas un trait de la couleur de la barre lue qui se vide pendant le passage.
    pub(super) fn draw_sb_prompt(&self, gl: &mut Gl) {
        let Some((_, a, b, cat)) = self.sb_prompt.as_ref() else { return };
        if self.ov_visible() {
            return;
        }
        let t = crate::play_pos_ms().unwrap_or(*a);
        let rem = (((*b - t) as f32) / ((*b - *a).max(1) as f32)).clamp(0.0, 1.0);
        let secs = ((*b - t).max(0) + 999) / 1000;
        // entrée : glissement + fondu (220 ms depuis le début du passage)
        let e = (((t - *a) as f32) / 220.0).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - e) * (1.0 - e);
        let col = self.sb_cfg(cat).2;
        let label = sb_label(cat).to_uppercase();
        let (l1, l2, ok) = ("Appuyez sur", "pour passer", "OK");
        let lw = gl.measure(&label, 18, 2);
        let w1 = gl.measure(l1, 28, 1);
        let wok = gl.measure(ok, 18, 2) + 22.0;
        let w2 = gl.measure(l2, 28, 1);
        let line2 = w1 + 10.0 + wok + 10.0 + w2;
        let st = format!("{secs} s");
        let sw = gl.measure(&st, 22, 1);
        let (h, tile) = (108.0, 64.0);
        let w = 22.0 + tile + 22.0 + lw.max(line2) + 34.0 + sw + 26.0;
        let (x, y) = (48.0 - 36.0 * (1.0 - e), 48.0);
        let ga = gl.alpha;
        gl.alpha = e;
        gl.rrect(x, y, w, h, 26.0, [0.055, 0.055, 0.06, 0.86]);
        gl.ring(x, y, w, h, 26.0, 1.5, [1.0, 1.0, 1.0, 0.1]);
        // tuile de la catégorie
        let (tx, ty) = (x + 22.0, y + (h - tile) / 2.0 - 3.0);
        gl.rrect(tx, ty, tile, tile, 18.0, col);
        let lum = 0.3 * col[0] + 0.59 * col[1] + 0.11 * col[2];
        gl.icon(ic::SKIP_NEXT, tx + tile / 2.0, ty + tile / 2.0, 40, true, if lum > 0.55 { [0.05, 0.05, 0.05, 1.0] } else { WHITE });
        // textes
        let x2 = tx + tile + 22.0;
        gl.text(&label, x2, y + 42.0, 18, 2, [0.72, 0.72, 0.72, 1.0], lw + 4.0);
        let by = y + 80.0;
        gl.text(l1, x2, by, 28, 1, WHITE, w1 + 4.0);
        let kx = x2 + w1 + 10.0;
        gl.ring(kx, by - 27.0, wok, 34.0, 8.0, 2.0, WHITE);
        gl.text(ok, kx + 11.0, by - 3.0, 18, 2, WHITE, wok);
        gl.text(l2, kx + wok + 10.0, by, 28, 1, WHITE, w2 + 4.0);
        // secondes restantes, à droite
        gl.text(&st, x + w - 26.0 - sw, y + h / 2.0 + 4.0, 22, 1, [0.72, 0.72, 0.72, 1.0], sw + 4.0);
        // trait qui se vide, collé en bas de la carte d'un bord à l'autre et qui suit ses coins arrondis (comme la
        // barre de visionnage sous les miniatures), sans piste grise dessous
        if rem > 0.0 {
            gl.rrect_part(x, y + h - 6.0, w * rem, 6.0, x, y, w, h, 26.0, self.bar_color(true));
        }
        gl.alpha = ga;
    }

    pub(super) fn want_small(&mut self, u: &str) {
        if !u.is_empty() && !self.avatars.contains_key(u) && self.avatar_asked.insert(u.to_owned()) {
            fetch_small_img(&self.c, u);
        }
    }

    /// Réglage d'une catégorie SponsorBlock : (visible sur la barre, action 0 rien / 1 couper le son / 2 confirmer
    /// avec OK / 3 passer, couleur). « sb_<cat> » = « v a rrggbb » ; sans réglage : d'après l'ancien réglage global.
    pub(super) fn sb_cfg(&self, cat: &str) -> (bool, u8, Rgba) {
        sb_cfg_in(&self.prefs, cat)
    }

    /// Vidéo entière d'une catégorie : (étiquette affichée, rubriques où elle est masquée). « sbv_<cat> » =
    /// « 1 home,chan » (« - » : nulle part, « * » : partout) ; sans réglage : d'après l'ancien réglage global.
    pub(super) fn sbv(&self, cat: &str) -> (bool, Vec<String>) {
        sbv_in(&self.prefs, cat)
    }

    fn sbv_set(&mut self, cat: &str, label: bool, places: &[String]) {
        let p = if places.is_empty() { "-".to_owned() } else { places.join(",") };
        self.set_pref(&format!("sbv_{cat}"), &format!("{} {p}", label as u8));
    }

    /// Étiquette affichée pour cette catégorie ?
    pub(super) fn sbv_label(&self, cat: &str) -> bool {
        self.sbv(cat).0
    }

    /// Vidéo entière (catégorie connue par SponsorBlock) masquée dans cette rubrique ?
    pub(super) fn sb_hide(&self, id: &str, place: &str) -> bool {
        match self.sbf.get(id) {
            Some(Some(c)) => self.sbv(c).1.iter().any(|x| x == "*" || x == place),
            _ => false,
        }
    }

    /// Une étiquette ou un masquage est actif : les vidéos entières des cartes sont demandées.
    pub(super) fn sbv_any(&self) -> bool {
        SBV_CATS.iter().any(|c| {
            let (l, p) = self.sbv(c.0);
            l || !p.is_empty()
        })
    }

    /// Retire des listes déjà chargées les vidéos entières masquées dans leur rubrique.
    pub(super) fn sbv_apply(&mut self) {
        let cfg: Vec<(&str, Vec<String>)> = SBV_CATS.iter().map(|c| (c.0, self.sbv(c.0).1)).filter(|c| !c.1.is_empty()).collect();
        if cfg.is_empty() {
            return;
        }
        let full: Vec<(&String, &String)> = self.sbf.iter().filter_map(|(k, v)| v.as_ref().map(|c| (k, c))).collect();
        let hidden = |place: &str| -> HashSet<String> {
            full.iter()
                .filter(|(_, c)| cfg.iter().any(|(k, p)| k == c && p.iter().any(|x| x == "*" || x == place)))
                .map(|(id, _)| (*id).clone())
                .collect()
        };
        let places = ["home", "subs", "search", "chan", "sugg", "gaming", "podcasts", "live", "music", "news", "sports", "lib"];
        let h: HashMap<&str, HashSet<String>> = places.iter().map(|p| (*p, hidden(p))).collect();
        drop(full);
        fn strip(rows: &mut Vec<Row>, h: &HashSet<String>) {
            if h.is_empty() {
                return;
            }
            for r in rows.iter_mut() {
                r.items.retain(|x| !h.contains(&x.id));
            }
            rows.retain(|r| !r.items.is_empty());
        }
        strip(&mut self.home, &h["home"]);
        strip(&mut self.subs, &h["subs"]);
        strip(&mut self.srows, &h["subs"]);
        for v in self.stabs.values_mut() {
            strip(v, &h["subs"]);
        }
        strip(&mut self.sres, &h["search"]);
        strip(&mut self.chan_rows, &h["chan"]);
        self.sugg.retain(|x| !h["sugg"].contains(&x.id));
        for p in self.lstack.iter_mut().chain(self.pcache.values_mut().map(|x| &mut x.1)) {
            if !p.b.starts_with("VL") {
                strip(&mut p.rows, &h[sbv_place(&p.b)]);
            }
        }
        // sélection gardée dans les listes raccourcies
        let lens: Vec<usize> = self.rows().iter().map(|r| r.items.len()).collect();
        self.cols.resize(lens.len(), 0);
        for (c, l) in self.cols.iter_mut().zip(&lens) {
            *c = (*c).min(l.saturating_sub(1));
        }
        self.r = self.r.min(lens.len().saturating_sub(1));
    }

    /// Page « Vidéo entière » : haut / bas choisit la ligne (étiquette, puis les rubriques), gauche / droite la
    /// catégorie, OK coche ou décoche.
    fn key_sbfull(&mut self, k: i32) -> bool {
        let (mut r, mut c) = self.sbvp;
        let n = SBV_PLACES.len() + 1;
        match k {
            19 => r = r.saturating_sub(1),
            20 => r = (r + 1).min(n - 1),
            21 if c > 0 => c -= 1,
            21 | 4 | 111 => self.set_in = false,
            22 => c = (c + 1).min(SBV_CATS.len() - 1),
            23 | 66 | 96 => {
                let cat = SBV_CATS[c].0;
                let (mut l, mut p) = self.sbv(cat);
                let all = p.iter().any(|x| x == "*");
                if r == 0 {
                    l = !l;
                } else if r == 1 {
                    p = if all { vec![] } else { vec!["*".into()] };
                } else {
                    let pl = SBV_PLACES[r - 1].0;
                    if all {
                        // « Partout » coché : décocher une rubrique garde toutes les autres
                        p = SBV_PLACES[1..].iter().map(|x| x.0.to_owned()).filter(|x| x != pl).collect();
                    } else if let Some(i) = p.iter().position(|x| x == pl) {
                        p.remove(i);
                    } else {
                        p.push(pl.into());
                    }
                    if SBV_PLACES[1..].iter().all(|x| p.iter().any(|y| y == x.0)) {
                        p = vec!["*".into()];
                    }
                }
                self.sbv_set(cat, l, &p);
                self.sbv_apply();
            }
            _ => {}
        }
        self.sbvp = (r, c);
        true
    }

    /// Page « Vidéo entière » (colonne de droite des Paramètres) : une colonne par catégorie (pastille), une ligne
    /// pour l'étiquette puis une par rubrique ; coche = masquées dans cette rubrique.
    fn draw_sbfull(&self, gl: &mut Gl, cx: f32) {
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        const OFF: Rgba = [0.5, 0.5, 0.5, 1.0];
        let t = "Vidéo entière";
        let tw = gl.measure(t, 40, 2);
        gl.text(t, cx - tw / 2.0, 236.0, 40, 2, FOC, 1200.0);
        let h = "Vidéos signalées à SponsorBlock comme entièrement sponsorisées, de l'autopromotion ou en accès exclusif";
        let hw = gl.measure(h, 22, 0).min(1150.0);
        gl.text(h, cx - hw / 2.0, 274.0, 22, 0, TXT, 1150.0);
        let (r, c) = self.sbvp;
        let (lx, lw) = (cx - 580.0, 520.0);
        let col_x = |i: usize| cx + 30.0 + 190.0 * i as f32;
        // en-têtes : pastille de chaque catégorie
        for (i, (cat, _)) in SBV_CATS.iter().enumerate() {
            let w = 46.0 * 0.8 + gl.measure(match *cat {
                "exclusive_access" => "Exclusif",
                "selfpromo" => "Autopromo",
                _ => "Sponsor",
            }, (22.0 * 0.8) as u16, 1) + 16.0 * 0.8;
            self.draw_sb_pill(gl, cat, col_x(i) - w / 2.0, 296.0, 0.8);
        }
        let cfg: Vec<(bool, Vec<String>)> = SBV_CATS.iter().map(|x| self.sbv(x.0)).collect();
        // fonds des cases, puis sélection qui glisse de case en case
        let row_y = |row: usize| 344.0 + 50.0 * row as f32 + if row >= 2 { 12.0 } else { 0.0 };
        for row in 0..SBV_PLACES.len() + 1 {
            if self.set_in && r == row {
                gl.rrect(lx, row_y(row), cx + 450.0 - lx + 60.0, 46.0, 23.0, [1.0, 1.0, 1.0, 0.08]);
            }
            for i in 0..cfg.len() {
                gl.circle(col_x(i), row_y(row) + 23.0, 21.0, OPT);
            }
        }
        let to = (r < SBV_PLACES.len() + 1 && c < cfg.len()).then(|| ([col_x(c) - 21.0, row_y(r) + 2.0, 42.0, 42.0], 21.0, 1.0));
        let hl = self.blk_set(gl, 5, to);
        for row in 0..SBV_PLACES.len() + 1 {
            let y = 344.0 + 50.0 * row as f32 + if row >= 2 { 12.0 } else { 0.0 };
            let here = self.set_in && r == row;
            let label = match row {
                0 => "Étiquette sur les cartes et dans le lecteur",
                1 => "Masquées partout",
                _ => SBV_PLACES[row - 1].1,
            };
            let ix = if row >= 2 { 60.0 } else { 26.0 };
            gl.text(label, lx + ix, y + 32.0, 24, if row < 2 { 1 } else { 0 }, if here { FOC } else { TXT }, lw - ix);
            for (i, (l, p)) in cfg.iter().enumerate() {
                let all = p.iter().any(|x| x == "*");
                let (on, dim) = match row {
                    0 => (*l, false),
                    1 => (all, false),
                    _ => (all || p.iter().any(|x| x == SBV_PLACES[row - 1].0), all),
                };
                let x = col_x(i);
                let q = [x - 21.0, y + 2.0, 42.0, 42.0];
                if row == 0 {
                    gl.icon(if on { ic::VISIBILITY } else { ic::VISIBILITY_OFF }, x, y + 23.0, 26, false, ink(hl, if on { FOC } else { OFF }, q));
                } else if on {
                    gl.icon(ic::CHECK, x, y + 23.0, 28, false, ink(hl, if dim { OFF } else { FOC }, q));
                }
            }
        }
    }

    pub(super) fn sb_set(&mut self, cat: &str, vis: bool, act: u8, c: Rgba) {
        let hx = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.set_pref(&format!("sb_{cat}"), &format!("{} {} {:02x}{:02x}{:02x}", vis as u8, act, hx(c[0]), hx(c[1]), hx(c[2])));
    }

    /// SponsorBlock utile pour au moins une catégorie (sinon on ne demande pas les passages).
    pub(super) fn sb_any(&self) -> bool {
        SB_CATS.iter().any(|c| {
            let (v, a, _) = self.sb_cfg(c.0);
            v || a > 0
        })
    }

    /// Passage affiché sur la barre de lecture.
    pub(super) fn skip_on(&self, cat: &str) -> bool {
        cat != "poi_highlight" && self.sb_cfg(cat).0
    }

    /// Passage SponsorBlock en cours, selon l'action de sa catégorie : son coupé le temps du passage, fenêtre
    /// « OK pour passer » (OK passe, Retour la ferme), ou saut direct à sa fin (une fois par passage).
    pub(super) fn check_skip(&mut self) -> bool {
        let Some(t) = crate::play_pos_ms() else { return false };
        let cur = self.skips.iter().enumerate().find(|(_, g)| g.2 != "poi_highlight" && g.1 > g.0 && t >= g.0 && t < g.1 - 300).map(|(i, g)| (i, g.0, g.1, g.2.clone()));
        let mut changed = false;
        // couper le son
        let mute = cur.as_ref().is_some_and(|c| self.sb_cfg(&c.3).1 == 1);
        if mute != self.sb_muted {
            self.sb_muted = mute;
            crate::set_mute(mute);
            if mute {
                self.toast(format!("Son coupé : {}", sb_label(&cur.as_ref().unwrap().3)));
            }
            changed = true;
        }
        // fenêtre fermée en sortant du passage (fin atteinte : la barre est à 0 %)
        if self.sb_prompt.as_ref().is_some_and(|p| cur.as_ref().map(|c| c.0) != Some(p.0)) {
            self.sb_prompt = None;
            changed = true;
        }
        let Some((i, a, end, cat)) = cur else { return changed };
        if self.skipped.contains(&i) {
            return changed;
        }
        match self.sb_cfg(&cat).1 {
            3 => {
                self.skipped.insert(i);
                self.sb_skip_now(end, &cat)
            }
            2 => {
                if self.sb_prompt.is_none() {
                    self.sb_prompt = Some((i, a, end, cat));
                    changed = true;
                }
                changed
            }
            _ => changed,
        }
    }

    /// Saut à la fin d'un passage SponsorBlock (jusqu'à la fin de la vidéo : vidéo suivante).
    pub(super) fn sb_skip_now(&mut self, end: i64, cat: &str) -> bool {
        let Some(t) = crate::play_pos_ms() else { return false };
        let dur = self.playing.as_ref().map_or(0, |p| p.dur);
        let cat = cat.to_owned();
        // segment jusqu'à la fin : vidéo suivante (comme la fin naturelle)
        if dur > 0 && end >= dur - 1500 {
            crate::l!("SponsorBlock : {cat} jusqu'à la fin");
            self.toast(skip_label(&cat));
            super::send(Ev::Ended);
            return true;
        }
        crate::l!("SponsorBlock : {cat} {:.1} → {:.1} s", t as f64 / 1000.0, end as f64 / 1000.0);
        if crate::play_seek(end) {
            self.toast(skip_label(&cat));
        }
        true
    }

    pub(super) fn start_voice(&mut self) {
        self.vlisten = true;
        self.vtext.clear();
        self.vlvl.snap(0.0);
        crate::jv::voice(true);
    }

    pub(super) fn stop_voice(&mut self) {
        self.vlisten = false;
        crate::jv::voice(false);
    }

    /// Événements de la reconnaissance vocale.
    pub(super) fn on_voice(&mut self, s: i32, t: String, lvl: f32) {
        match s {
            // recherche transmise par l'Assistant : résultats directs (la lecture en cours s'arrête)
            10 => {
                self.picker = None;
                if self.playing.is_some() {
                    self.stop_playing();
                }
                // recherche dictée (Assistant, téléphone) : le clavier TV ne s'ouvre pas
                self.open_search_at(false);
                if self.ime_open {
                    self.ime_open = false;
                    crate::jv::ime(false, "");
                }
                self.sq = t.clone();
                self.run_search(t);
            }
            -3 if self.playing.is_none() => {
                self.open_search();
                self.start_voice();
            }
            3 if self.vlisten => self.vtext = t,
            6 if self.vlisten => self.vlvl.set(lvl),
            4 if self.vlisten && self.vfor == 3 => {
                self.vlisten = false;
                self.vfor = 0;
                if t.trim().is_empty() {
                    self.toast("Je n'ai pas compris");
                } else {
                    let id = self.playing_id.clone().unwrap_or_default();
                    self.confirm = Some((format!("fb:{id}"), t.trim().to_owned()));
                }
            }
            4 if self.vlisten && self.vfor == 2 => {
                self.vlisten = false;
                self.vfor = 0;
                if t.trim().is_empty() {
                    self.toast("Je n'ai pas compris");
                } else if let Some(c) = self.comments.get(self.copen) {
                    let id = self.comments_for.clone().unwrap_or_default();
                    self.confirm = Some((format!("reply:{id}:{}", c.id), t.trim().to_owned()));
                }
            }
            4 if self.vlisten && self.vfor == 1 => {
                self.vlisten = false;
                self.vfor = 0;
                if t.trim().is_empty() {
                    self.toast("Je n'ai pas compris");
                } else {
                    // confirmation avant de publier (texte dicté affiché)
                    let id = self.comments_for.clone().unwrap_or_default();
                    self.confirm = Some((format!("comment:{id}"), t.trim().to_owned()));
                }
            }
            4 if self.vlisten => {
                self.vlisten = false;
                if t.trim().is_empty() {
                    self.toast("Je n'ai pas compris");
                } else {
                    self.sq = t.clone();
                    self.run_search(t);
                }
            }
            -2 => {
                self.vlisten = false;
                self.toast("Autorisez le micro pour la recherche vocale");
            }
            -1 if self.vlisten => {
                self.vlisten = false;
                self.vfor = 0;
                // 7 : rien de reconnu, 6 : pas de parole, 9 : micro refusé
                let m = match t.as_str() {
                    "6" | "7" => "Je n'ai pas compris",
                    "9" | "permission" => "Micro non autorisé",
                    "indisponible" => "Reconnaissance vocale indisponible sur cette TV",
                    _ => "Recherche vocale impossible",
                };
                self.toast(m);
            }
            _ => {}
        }
    }

    /// Réglage du clavier de recherche : 0 clavier par défaut, 1 par défaut + clavier TV, 2 clavier TV seul.
    pub(super) fn kbd_mode(&self) -> u8 {
        match self.pref("kbd") {
            "both" => 1,
            "tv" => 2,
            _ => 0,
        }
    }

    /// Ouvre le clavier TV sur la barre de recherche.
    pub(super) fn open_ime(&mut self) {
        self.sfoc = 5;
        self.ime_open = true;
        self.ime_sel = None;
        crate::jv::ime(true, &self.sq);
    }

    /// Texte du clavier TV : comme une frappe sur notre clavier (suggestions, recherche automatique).
    pub(super) fn ime_typed(&mut self) {
        self.typed();
    }

    pub(super) fn ime_search(&mut self, q: String) {
        self.run_search(q);
    }

    pub(super) fn open_search(&mut self) {
        self.open_search_at(true);
    }

    /// Recherche ouverte (ime : le clavier TV s'ouvre tout de suite quand il est seul ; depuis le menu de gauche,
    /// non : droite deux fois mène à la barre, OK l'ouvre).
    pub(super) fn open_search_at(&mut self, ime: bool) {
        self.hsearch = false;
        self.sscope = "";
        self.tab = 3;
        self.rail = false;
        self.sfoc = 1;
        self.skey = 0;
        self.skm = 0;
        self.sli2 = 0;
        if self.shist.is_empty() {
            if let Ok(s) = std::fs::read_to_string(format!("{}/search.txt", self.c.files)) {
                self.shist = s.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
            }
        }
        if self.hshist.is_empty() {
            if let Ok(s) = std::fs::read_to_string(format!("{}/hsearch.txt", self.c.files)) {
                self.hshist = s.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
            }
        }
        self.reset_focus();
        // clavier TV uniquement : il s'ouvre tout de suite sur la barre (sauf depuis le menu : sur le micro)
        if self.kbd_mode() == 2 {
            if ime {
                self.open_ime();
            } else {
                self.sfoc = 3;
            }
        }
    }

    pub(super) fn ask_suggest(&mut self) {
        if self.sq.trim().is_empty() || self.hsearch || scope_local(self.sscope) {
            self.ssug.clear();
        } else {
            fetch_suggest(&self.c, &self.sq);
        }
    }

    /// Liste de gauche (comme l'appli TV) : recherches passées qui commencent par la saisie (icône horloge),
    /// complétées par les suggestions de YouTube (loupe ; pas dans l'historique). 10 lignes quand rien n'est
    /// affiché sous le clavier, 5 sinon (recommandations sans saisie, résultats dès 4 caractères).
    pub(super) fn slist(&self) -> Vec<(String, bool)> {
        let q = self.sq.trim().to_lowercase();
        let n = if !self.rows().is_empty() || self.sq.trim().chars().count() >= 4 { 5 } else { 10 };
        // Paramètres, Abonnements : les réglages, les chaînes qui contiennent la saisie
        if self.sscope == "set" {
            return set_find(&self.sq).into_iter().take(n).map(|i| (set_title(&SETTINGS[i]).to_owned(), false)).collect();
        }
        if self.sscope == "subs" {
            let w: Vec<String> = norm_q(&self.sq).split_whitespace().map(str::to_owned).collect();
            let list = self.sub_full.as_ref().or(self.spage.as_ref().map(|p| &p.list));
            return list
                .into_iter()
                .flatten()
                .filter(|e| e.kind == 1 && w.iter().all(|x| norm_q(&e.title).contains(x.as_str())))
                .take(n)
                .map(|e| (e.title.clone(), false))
                .collect();
        }
        let past = if self.hsearch { &self.hshist } else { &self.shist };
        let mut v: Vec<(String, bool)> = past.iter().filter(|h| h.to_lowercase().starts_with(&q)).take(n).map(|h| (h.clone(), true)).collect();
        if !self.hsearch && !scope_local(self.sscope) && !q.is_empty() {
            for s in &self.ssug {
                if v.len() >= n {
                    break;
                }
                if !v.iter().any(|x| x.0.to_lowercase() == s.to_lowercase()) {
                    v.push((s.clone(), false));
                }
            }
        }
        v
    }

    /// Garde une recherche dans la liste des recherches passées (accueil ou historique).
    fn remember_search(&mut self, q: &str) {
        let q = q.trim().to_owned();
        if q.is_empty() || matches!(self.sscope, "set" | "subs") {
            return;
        }
        let (list, file) = if self.hsearch { (&mut self.hshist, "hsearch.txt") } else { (&mut self.shist, "search.txt") };
        if list.first() == Some(&q) {
            return;
        }
        list.retain(|h| h != &q);
        list.insert(0, q);
        list.truncate(30);
        let _ = std::fs::write(format!("{}/{file}", self.c.files), list.join("\n"));
    }

    /// Recherche pendant la saisie (dès 4 caractères) : résultats sous le clavier, sans prendre la sélection.
    pub(super) fn auto_search(&mut self) {
        let q = self.sq.trim().to_owned();
        // rubrique cherchée par l'API officielle : seulement à la validation (quota)
        if q.chars().count() < 4 || self.tab != 3 || scope_api(self.sscope) {
            return;
        }
        // la requête envoyée est `sq` tel quel : le résultat n'est gardé que si la saisie n'a pas changé
        let q = self.sq.clone();
        self.squiet = q.clone();
        if self.hsearch {
            if let Some(ck) = self.web_cookie.clone() {
                fetch_hsearch(&self.c, ck, &q);
            }
        } else if scope_local(self.sscope) {
            self.local_search(&q);
        } else {
            fetch_search(&self.c, &q, self.sscope);
        }
    }

    /// Recherche dans la liste ouverte (À regarder plus tard : titre ou chaîne ; Playlists : nom) : sur place.
    fn local_search(&self, q: &str) {
        if matches!(self.sscope, "set" | "subs") {
            return;
        }
        let words: Vec<String> = norm_q(q).split_whitespace().map(str::to_owned).collect();
        let pl = self.sscope == "pl";
        let items: Vec<Item> = self
            .lstack
            .first()
            .into_iter()
            .flat_map(|p| p.rows.iter())
            .flat_map(|r| r.items.iter())
            .filter(|it| {
                let h = norm_q(&if pl { it.title.clone() } else { format!("{} {}", it.title, it.ch) });
                words.iter().all(|w| h.contains(w.as_str()))
            })
            .cloned()
            .collect();
        let rows = if items.is_empty() { vec![] } else { vec![Row { title: String::new(), items }] };
        send(Ev::Search(q.to_owned(), rows));
    }

    fn run_search(&mut self, q: String) {
        let q = q.trim().to_owned();
        if q.is_empty() {
            return;
        }
        self.sq = q.clone();
        self.squiet.clear();
        self.remember_search(&q);
        if self.hsearch {
            self.sres.clear();
            match self.web_cookie.clone() {
                Some(ck) => {
                    
                    fetch_hsearch(&self.c, ck, &q);
                }
                None => self.toast("Session web non reliée (Paramètres > Historique YouTube)"),
            }
            return;
        }
        self.sres.clear();
        if self.sscope == "set" {
            // réglage trouvé : retour aux Paramètres, sur ce réglage
            match set_find(&q).first().copied() {
                Some(i) => {
                    self.leave_search();
                    self.set_c = (0..i).rev().find(|&c| matches!(SETTINGS[c], SetE::Cat { .. })).unwrap_or(0);
                    self.set_i = i;
                    self.set_lv = true;
                    self.set_in = false;
                    self.set_bar = false;
                }
                None => self.toast("Aucun réglage trouvé"),
            }
            return;
        }
        if self.sscope == "subs" {
            // chaînes filtrées : retour aux Abonnements, sur la première
            self.leave_search();
            self.sub_q = q.clone();
            self.apply_sub_filter(true);
            return;
        }
        if scope_local(self.sscope) {
            self.local_search(&q);
            return;
        }
        fetch_search(&self.c, &q, self.sscope);
    }

    fn typed(&mut self) {
        // dès 4 caractères, les résultats affichés restent jusqu'à ceux de la nouvelle saisie
        let n = self.sq.trim().chars().count();
        if n < 4 {
            self.sres.clear();
        }
        self.sauto = n >= 4;
        self.sask = true;
        self.sli2 = 0;
        self.focus_at = Instant::now();
    }

    /// Touches de la recherche (appli TV) : liste à gauche, clavier, puis les rangées (recommandations ou résultats).
    /// Quitte la recherche : retour à la page d'où on l'a ouverte (barre de l'accueil), sinon à l'accueil.
    fn leave_search(&mut self) {
        if self.hsearch || !self.sscope.is_empty() {
            self.hsearch = false;
            self.sscope = "";
            self.sq.clear();
            self.sres.clear();
            self.ssug.clear();
        }
        match self.search_back.take() {
            Some((tab, r, cols)) => {
                self.tab = tab;
                self.reset_focus();
                if r < self.rows().len() {
                    self.r = r;
                    self.cols = cols;
                    self.ax.clear();
                    self.ay.snap(r as f32);
                }
            }
            None => {
                self.tab = 0;
                self.reset_focus();
            }
        }
    }

    /// Gauche depuis le bord de la recherche : bouton ← (ouverte depuis l'accueil) ou menu de gauche.
    fn search_left(&mut self) {
        if self.search_back.is_some() {
            self.sfrom = self.sfoc;
            self.sfoc = 4;
        } else {
            self.rail = true;
            self.rail_acct = false;
            self.ri = 0;
        }
    }

    pub(super) fn key_search(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        if matches!(k, 4 | 111) {
            if self.sfoc == 2 && !self.sres.is_empty() {
                self.sfoc = 1;
            } else {
                self.leave_search();
            }
            return true;
        }
        // bouton ← : OK revient en arrière, droite retourne à la recherche
        if self.sfoc == 4 {
            match k {
                _ if ok => self.leave_search(),
                22 => {
                    self.sfoc = if self.sfrom == 2 && !self.sres.is_empty() {
                        2
                    } else if self.slist().is_empty() {
                        1
                    } else {
                        0
                    }
                }
                19 => self.sfoc = 3,
                20 if !self.rows().is_empty() => {
                    self.sfoc = 2;
                    self.r = 0;
                }
                _ => {}
            }
            return true;
        }
        // écoute en cours : toute touche l'arrête
        if self.vlisten {
            self.stop_voice();
            return true;
        }
        let list: Vec<String> = self.slist().into_iter().map(|x| x.0).collect();
        let kbm = self.kbd_mode();
        // sous la barre : notre clavier, ou (clavier TV seul) la liste puis les résultats
        let below = |me: &Self| if kbm < 2 { 1 } else if !list.is_empty() { 0 } else if !me.rows().is_empty() { 2 } else { 5 };
        match self.sfoc {
            // barre de recherche (avec le clavier TV) : OK ouvre le clavier de la TV
            5 => match k {
                _ if ok => self.open_ime(),
                21 => self.sfoc = 3,
                20 => {
                    self.sfoc = below(self);
                    self.r = 0;
                }
                _ => {}
            },
            3 => match k {
                20 => {
                    self.sfoc = below(self);
                    self.r = 0;
                }
                22 if kbm > 0 => self.sfoc = 5,
                21 => self.search_left(),
                _ if ok => self.start_voice(),
                _ => {}
            },
            0 => match k {
                19 if self.sli2 == 0 => self.sfoc = if kbm > 0 { 5 } else { 3 },
                22 if kbm == 2 => {
                    if !self.rows().is_empty() {
                        self.sfoc = 2;
                        self.r = 0;
                    }
                }
                19 => self.sli2 = self.sli2.saturating_sub(1),
                // bas depuis la dernière ligne : les résultats affichés dessous
                20 if self.sli2 + 1 >= list.len() => {
                    if !self.rows().is_empty() {
                        self.sfoc = 2;
                        self.r = 0;
                    }
                }
                20 => self.sli2 += 1,
                22 => {
                    self.sfoc = 1;
                    self.skey = (self.sli2.min(3)) * 8;
                }
                21 => self.search_left(),
                _ if ok => {
                    if let Some(q) = list.get(self.sli2).cloned() {
                        self.run_search(q);
                    }
                }
                _ => {}
            },
            1 => {
                let (r, c) = (self.skey / 8, self.skey % 8);
                match k {
                    21 if r < 4 && c == 0 => {
                        if list.is_empty() {
                            self.search_left();
                        } else {
                            self.sfoc = 0;
                            self.sli2 = r.min(list.len() - 1);
                        }
                    }
                    21 if r < 4 => self.skey -= 1,
                    21 => self.skey = 32 + (self.skey - 32).saturating_sub(1),
                    22 if r < 4 && c < 7 => self.skey += if r == 3 && c == 6 { 0 } else { 1 },
                    22 if r == 4 => self.skey = (self.skey + 1).min(34),
                    19 if r == 4 => self.skey = 24 + [0, 2, 4][self.skey - 32],
                    19 if r > 0 => self.skey -= 8,
                    // haut depuis la première rangée : la barre (clavier TV proposé), sinon le micro
                    19 => self.sfoc = if kbm == 1 { 5 } else { 3 },
                    20 if r < 3 => self.skey = if r == 2 && c == 7 { 30 } else { self.skey + 8 },
                    20 if r == 3 => self.skey = 32 + [0, 0, 1, 1, 2, 2, 2, 2][c],
                    20 if r == 4 && !self.rows().is_empty() => {
                        self.sfoc = 2;
                        self.r = 0;
                    }
                    _ if ok && r == 4 => match self.skey - 32 {
                        0 => {
                            self.sq.push(' ');
                            self.typed();
                        }
                        1 => {
                            self.sq.clear();
                            self.typed();
                        }
                        _ => {
                            let q = self.sq.clone();
                            self.run_search(q);
                        }
                    },
                    _ if ok => match KB[self.skm as usize][self.skey] {
                        "⌫" => {
                            self.sq.pop();
                            self.typed();
                        }
                        "&123" => self.skm = 1,
                        "ABC" => self.skm = 0,
                        "🌐" => self.skm = if self.skm == 2 { 0 } else { 2 },
                        "" => {}
                        ch => {
                            if self.sq.chars().count() < 120 {
                                self.sq.push_str(ch);
                                self.typed();
                            }
                        }
                    },
                    _ => {}
                }
            }
            _ => {
                let c = self.cols.get(self.r).copied().unwrap_or(0);
                let len = self.rows().get(self.r).map_or(0, |r| r.items.len());
                let n = self.rows().len();
                match k {
                    19 if self.r == 0 => self.sfoc = if kbm == 2 { if list.is_empty() { 5 } else { 0 } } else { 1 },
                    19 => self.r -= 1,
                    20 if self.r + 1 < n => {
                        self.r += 1;
                        // recherche dans l'historique : jours suivants quand on approche du bas
                        if self.hsearch && !self.smore.is_empty() && !self.sbusy && self.r + 4 >= n {
                            if let Some(ck) = self.web_cookie.clone() {
                                self.sbusy = true;
                                fetch_hsearch_more(&self.c, ck, &self.sq, &self.smore);
                            }
                        }
                    }
                    21 if c > 0 => self.cols[self.r] = c - 1,
                    21 => self.search_left(),
                    22 if c + 1 < len => self.cols[self.r] = c + 1,
                    _ if ok => {
                        if let Some(id) = self.cur().map(|x| x.id.clone()) {
                            // vidéo ouverte depuis une recherche automatique : la recherche est gardée
                            let q = self.sq.clone();
                            self.remember_search(&q);
                            if id.len() == 24 && id.starts_with("UC") {
                                self.open_channel(&id);
                            } else {
                                self.play(id, Some((self.r, c)));
                            }
                        }
                    }
                    _ => {}
                }
                self.focus_at = Instant::now();
            }
        }
        true
    }

    /// Carte de chaîne (résultats) : avatar rond de 296 px, nom gras centré, @identifiant et abonnés.
    /// Jeu (« Top des jeux en direct », appli TV, mesuré) : jaquette 213×297, titre 36 px sur 2 lignes,
    /// spectateurs en 24 px sur 2 lignes ; 249 px d'une carte à l'autre.
    fn draw_game_tile(&mut self, gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool) {
        let (w, h) = (213.0, 297.0);
        self.want_img_sized(&it.th, 426, 594);
        match self.avatars.get(&it.th) {
            Some(&t) => gl.rimage(t, x, y, w, h, 16.0, 1.0),
            None => gl.rrect(x, y, w, h, 16.0, [0.15, 0.15, 0.15, 1.0]),
        }
        if foc {
            gl.ring(x - 8.5, y - 8.5, w + 17.0, h + 17.0, 24.5, 9.0, FOC);
        }
        let tl = wrap(gl, &it.title, 36, 2, w, 2);
        for (k, l) in tl.iter().enumerate() {
            gl.text(l, x, y + 358.0 + 48.0 * k as f32, 36, 2, if foc { FOC } else { TXT }, w + 4.0);
        }
        let my = y + 358.0 + 48.0 * (tl.len().max(1) - 1) as f32 + 46.0;
        for (k, l) in wrap(gl, &it.ch, 24, 0, w, 2).iter().enumerate() {
            gl.text(l, x, my + 34.0 * k as f32, 24, 0, TXT, w + 4.0);
        }
    }

    /// Carte carrée de YouTube Music (appli TV, mesuré) : pochette 297×297 arrondie, titre 36 px sur 2 lignes,
    /// puis artiste et « Titre • vues » / « Playlist • titres » en 24 px.
    fn draw_square_tile(&mut self, gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool) {
        let d = 297.0;
        if it.th.starts_with("http") {
            self.want_img_sized(&it.th, 594, 594);
        }
        let pv = self.pv.as_ref().is_some_and(|p| p.shown && p.id == it.id && (p.rect.0 - x).abs() < 2.0 && (p.rect.1 - y).abs() < 2.0);
        if pv {
            // aperçu : le centre de la vidéo dans le carré (plan vidéo placé par tick_preview), pochette fondue
            gl.punch(x, y, d, d, 16.0);
            let a = self.pv_fade();
            if a > 0.0 {
                if let Some(&t) = self.avatars.get(&it.th).or_else(|| self.tex.get(&it.th)) {
                    gl.rimage(t, x, y, d, d, 16.0, a);
                }
            }
        } else {
            match self.avatars.get(&it.th).or_else(|| self.tex.get(&it.th)) {
                Some(&t) => gl.rimage(t, x, y, d, d, 16.0, 1.0),
                None => gl.rrect(x, y, d, d, 16.0, [0.15, 0.15, 0.15, 1.0]),
            }
        }
        if foc {
            gl.ring(x - 8.5, y - 8.5, d + 17.0, d + 17.0, 24.5, 9.0, FOC);
            // aperçu : titre, playlist (« Meilleurs classements ») ou mix
            if it.id.len() == 11 || it.id.starts_with("VL") {
                *self.foc_card.borrow_mut() = Some((it.id.clone(), x, y, d, d));
            }
        }
        // aperçu en cours : fondu noir depuis le bas (les barres restent lisibles sur une image claire), puis 3 barres
        // qui dansent en bas au centre (appli TV, mesuré : 3 px, 6 px d'écart, 17 px au plus, 19 px au-dessus du bas)
        if pv {
            let (g0, g1) = (y + d * 0.55, y + d - 16.0);
            gl.grad(x, g0, d, g1 - g0, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.62]);
            gl.rrect_part(x, g1, d, 16.0, x, y, d, d, 16.0, [0.0, 0.0, 0.0, 0.62]);
            let t = self.pv.as_ref().and_then(|p| p.shown_at).map_or(0.0, |s| s.elapsed().as_secs_f32());
            let cx = x + d / 2.0;
            for k in 0..3 {
                let ph = [0.0f32, 1.7, 3.1][k];
                let f = 0.5 + 0.5 * (t * [7.3f32, 9.1, 6.2][k] + ph).sin();
                let h = 5.0 + 12.0 * f;
                gl.rect(cx - 10.5 + 9.0 * k as f32, y + d - 19.0 - h, 3.0, h, FOC);
            }
        }
        let tl = wrap(gl, &it.title, 36, 2, d, 2);
        for (k, l) in tl.iter().enumerate() {
            gl.text(l, x, y + 358.0 + 48.0 * k as f32, 36, 2, if foc { FOC } else { TXT }, d + 4.0);
        }
        let my = y + 358.0 + 48.0 * (tl.len().max(1) - 1) as f32 + 46.0;
        gl.text(&it.ch, x, my, 24, 0, TXT, d);
        if !it.meta.is_empty() {
            gl.text(&it.meta, x, my + 38.0, 24, 0, TXT, d);
        }
    }

    fn draw_chan_tile(&mut self, gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool) {
        let d = 296.0;
        self.want_avatar(&it.id);
        match self.avatars.get(&it.id) {
            Some(&t) => gl.rimage(t, x, y, d, d, d / 2.0, 1.0),
            None => gl.circle(x + d / 2.0, y + d / 2.0, d / 2.0, [0.2, 0.2, 0.2, 1.0]),
        }
        if foc {
            gl.ring(x - 8.5, y - 8.5, d + 17.0, d + 17.0, d / 2.0 + 8.5, 9.0, FOC);
        }
        let cx = x + d / 2.0;
        let new = it.badges.split(',').any(|b| b == "NEW");
        for (s, py, px, f, c) in [(&it.title, 356.0, 36u16, 2u8, if foc { FOC } else { TXT }), (&it.ch, 398.0, 24, 0, TXT), (&it.meta, 434.0, 24, 0, TXT)] {
            if new && py == 434.0 {
                continue;
            }
            let w = gl.measure(s, px, f).min(d + 24.0);
            gl.text(s, cx - w / 2.0, y + py, px, f, c, d + 24.0);
        }
        // nouvelle vidéo sortie (pastille de la page Abonnements) : point bleu + « Nouvelle vidéo »
        if new {
            let l = "Nouvelle vidéo";
            let w = gl.measure(l, 24, 1) + 22.0;
            gl.circle(cx - w / 2.0 + 6.0, y + 426.0, 6.0, [0.24, 0.6, 0.96, 1.0]);
            gl.text(l, cx - w / 2.0 + 22.0, y + 434.0, 24, 1, TXT, d + 24.0);
        }
    }

    /// ⚙ du lecteur : action de l'entrée `sheet_i` (ordre de base, sans « Piste audio ») ; `real` : position
    /// affichée (rétablie si la liste reste ouverte, mémorisée pour le retour d'un sous-menu).
    fn sheet_gear(&mut self, real: usize) {
                    match self.sheet_i {
                        0 => {
                            self.sheet_back = Some(0);
                            self.sheet = 5;
                            let cur = self.q_force.as_ref().filter(|q| self.playing_id.as_deref() == Some(q.0.as_str())).map_or(0, |q| q.1);
                            self.sheet_i = self.qual_opts().iter().position(|q| *q == cur).unwrap_or(0);
                        }
                        1 => {
                            self.sheet_back = Some(1);
                            self.sheet = 1;
                            self.sheet_i = self.cc_sel.and_then(|s| self.cc_tracks.iter().position(|t| t.0 == s)).map_or(0, |p| p + 1);
                            if let Some(id) = self.playing_id.clone() {
                                refresh_cc_list(&self.c, &id);
                            }
                        }
                        2 => {
                            self.sheet_back = Some(2);
                            self.sheet = 6;
                            self.sheet_i = VOLS.iter().position(|v| v.1 == self.pref("drc")).unwrap_or(0);
                        }
                        // direct : vitesse seulement quand on est en retard (retour en arrière), pour rattraper le direct
                        3 if self.playing.as_ref().is_some_and(|p| p.live && p.dvr == 0) => self.toast("Vitesse : indisponible en direct"),
                        3 if self.playing.as_ref().is_some_and(|p| p.live) && self.live_lag().1 => self.toast("Vitesse : seulement en retard sur le direct"),
                        3 => {
                            self.sheet_back = Some(3);
                            self.sheet = 2;
                            self.sheet_i = SPEEDS.iter().position(|s| *s == self.speed).unwrap_or(3);
                        }
                        4 => {
                            self.sheet_back = Some(4);
                            self.sheet = 3;
                            self.sheet_i = if self.sleep_end { 1 } else if self.sleep_at.is_some() { 99 } else { 0 }.min(SLEEPS.len() - 1);
                        }
                        // cases à cocher : le menu reste ouvert, la case change
                        5 => self.looping = if self.looping.is_some() { None } else { self.playing_id.clone() },
                        6 => {
                            // format de l'image : d'origine (bandes noires) ou remplir l'écran (bords coupés)
                            let z = if self.pref("zoom") == "1" { "0" } else { "1" };
                            self.set_pref("zoom", z);
                        }
                        // Signaler la vidéo (motifs de l'API officielle) et avis sur l'appli, comme dans les Shorts
                        7 => {
                            if self.reasons.is_empty() || self.creport.take().is_some() {
                                self.reasons.clear();
                                fetch_reasons(&self.c);
                            }
                            self.sheet_back = Some(7);
                            self.sheet = 9;
                            self.sheet_i = 0;
                        }
                        8 => {
                            self.sheet_back = Some(8);
                            self.sheet = 11;
                            self.sheet_i = 0;
                        }
                        _ => self.geek = !self.geek,
                    }
        if self.sheet == 4 {
            self.sheet_i = real;
        }
        if let Some(b) = self.sheet_back.as_mut() {
            if real > 3 && *b + 1 == real {
                *b = real;
            }
        }
    }

    /// Pistes audio de la vidéo en cours (doublages).
    fn cur_tracks(&self) -> Vec<(String, String, bool)> {
        self.playing_id.as_ref().and_then(|id| self.res.get(id)).map(|r| r.0.tracks.clone()).unwrap_or_default()
    }

    /// Liste du menu « Piste audio » : les pistes de la vidéo, ou « Originale » seule (le sous-menu s'ouvre
    /// toujours, pour rester stable quand le défilement automatique passe d'un Short doublé à un autre qui ne l'est pas).
    fn menu_tracks(&self) -> Vec<(String, String, bool)> {
        let t = self.cur_tracks();
        if t.len() < 2 {
            vec![(self.cur_track(), "Originale".into(), true)]
        } else {
            t
        }
    }

    /// Piste jouée : celle choisie par le serveur, sinon celle par défaut.
    fn cur_track(&self) -> String {
        let r = self.playing_id.as_ref().and_then(|id| self.res.get(id));
        match r {
            Some(r) if !r.0.atrack.is_empty() => r.0.atrack.clone(),
            Some(r) => r.0.tracks.iter().find(|t| t.2).map(|t| t.0.clone()).unwrap_or_default(),
            None => String::new(),
        }
    }

    /// ⚙ → Qualité : « Auto » puis les qualités de la vidéo en cours (comme YouTube : rien au-dessus de la source).
    fn qual_opts(&self) -> Vec<i32> {
        let q = self.playing_id.as_ref().and_then(|id| self.res.get(id)).map(|r| r.0.quals.clone()).unwrap_or_default();
        if q.is_empty() {
            QUALS.to_vec()
        } else {
            std::iter::once(0).chain(q).collect()
        }
    }

    /// Onglet d'une chaîne (« Vidéos », « Playlists ») : petite carte 300×166, icône en haut, libellé gras en bas
    /// (mesuré sur l'appli TV).
    fn draw_tab_tile(gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool) {
        gl.rrect(x, y, 300.0, 166.0, 16.0, [0.13, 0.13, 0.13, 1.0]);
        if foc {
            gl.ring(x - 8.5, y - 8.5, 317.0, 183.0, 24.5, 9.0, FOC);
        }
        let icon = if it.badges.contains("PLAYLIST") {
            ic::PLAYLIST_PLAY
        } else if it.badges.contains("SHORTS") {
            ic::SHORTS
        } else if it.badges.contains("LIVE") || it.badges.contains("BROADCAST") || it.title == "En direct" {
            ic::SENSORS
        } else if it.badges.contains("PODCAST") || it.title == "Podcasts" {
            ic::PODCASTS
        } else {
            ic::SMART_DISPLAY
        };
        gl.icon(icon, x + 42.0, y + 40.0, 36, false, FOC);
        gl.text(&it.title, x + 24.0, y + 135.0, 30, 2, FOC, 260.0);
    }

    /// Ouvre un onglet de chaîne ou une playlist comme une page de la Bibliothèque ; Retour revient à la chaîne.
    fn open_from_chan(&mut self, b: String) {
        self.chan_tab_ret = Some((self.r, self.cols.clone()));
        let pre = self.cur().filter(|x| x.id == b).cloned();
        self.plbtn = 0;
        self.pl_loop = false;
        self.tab = 4;
        note_mix_seed(&b, &pre);
        self.lstack = vec![LPage { b: b.clone(), loading: true, pre, ..Default::default() }];
        fetch_page(&self.c, &b, self.web_cookie.clone());
        self.reset_focus();
    }

    /// Titre de rangée ; la rangée « Shorts » a le logo devant, comme l'appli TV.
    pub(super) fn row_title(gl: &mut Gl, row: &Row, x: f32, ty: f32, foc: bool) {
        let c = if foc { FOC } else { [0.87, 0.87, 0.87, 1.0] };
        // vidéos sous leur rangée de Shorts (split_push) : pas de titre
        if row.title.starts_with('\u{6}') {
            return;
        }
        // icône de la rangée (dessinée par l'appelant, voir row_icon) : le titre commence 72 px plus loin
        if let (Some(_), t) = row_icon(&row.title) {
            let r2 = Row { title: t.to_owned(), items: vec![] };
            return Self::row_title(gl, &r2, x + 72.0, ty, foc);
        }
        // logo devant le titre : seulement la rangée qui s'appelle « Shorts » (pas les Shorts séparés d'une rangée)
        if !row.items.is_empty() && row.items.iter().all(|x| x.short) && row.title.split('\u{2}').next() == Some("Shorts") {
            // rangée de Shorts : logo devant le titre (sous-titre éventuel dessous, comme les autres rangées)
            match row.title.split_once('\u{2}') {
                Some((t, sub)) => {
                    gl.icon(ic::SHORTS, x + 27.0, ty - 37.0, 36, false, c);
                    gl.text(t, x + 54.0, ty - 24.0, 30, 1, c, 1500.0);
                    gl.text(sub, x, ty + 10.0, 22, 0, [0.67, 0.67, 0.67, 1.0], 1600.0);
                }
                None => {
                    gl.icon(ic::SHORTS, x + 27.0, ty - 13.0, 36, false, c);
                    gl.text(&row.title, x + 54.0, ty, 30, 1, c, 1500.0);
                }
            }
        } else if let Some((t, sub)) = row.title.split_once('\u{2}') {
            // titre et sous-titre (« Recommandations » / « Basées sur vos abonnements… ») : le titre remonte de
            // 24 px, le sous-titre en dessous, les cartes descendent de 12 px (appli TV, mesuré)
            gl.text(t, x, ty - 24.0, 30, 1, c, 1600.0);
            gl.text(sub, x, ty + 10.0, 22, 0, [0.67, 0.67, 0.67, 1.0], 1600.0);
        } else {
            gl.text(&row.title, x, ty, 30, 1, c, 1600.0);
        }
    }

    /// Rangée de cartes (recommandations / résultats) à partir de x0 ; renvoie rien.
    pub(super) fn draw_row_items(&mut self, gl: &mut Gl, r: usize, x0: f32, ty: f32, foc_row: bool) {
        let Some(row) = self.rows().get(r).cloned() else { return };
        let cf = self.ax.get(r).map_or(0.0, |x| x.v);
        let c = self.cols.get(r).copied().unwrap_or(0);
        // positions cumulées : la largeur dépend du type de carte
        let sq = |it: &Item| it.badges.split(',').any(|b| b == "SQUARE");
        // carrés (297 px) : 333 d'une carte à l'autre ; jaquettes de jeux : 249 (appli TV)
        let wof = |it: &Item| if it.badges == "GAME" { 249.0 } else if it.id.len() == 24 && it.id.starts_with("UC") && !it.th.is_empty() { 336.0 } else if it.id.len() == 24 && it.id.starts_with("UC") { 332.0 } else if sq(it) { 333.0 } else if it.short { 342.0 } else { 564.0 };
        let mut xs = Vec::with_capacity(row.items.len());
        let mut acc = 0.0;
        for it in &row.items {
            xs.push(acc);
            acc += wof(it);
        }
        let shift = {
            let i = cf.floor().max(0.0) as usize;
            let f = cf - i as f32;
            xs.get(i).copied().unwrap_or(0.0) + f * row.items.get(i).map_or(0.0, |it| wof(it))
        };
        for (j, it) in row.items.iter().enumerate() {
            let x = x0 + xs[j] - shift;
            if x < -700.0 {
                continue;
            }
            if x > 1920.0 {
                break;
            }
            let foc = foc_row && j == c;
            // jaquette de jeu (identifiant de chaîne UC… et image) : avant les cartes de chaîne
            if it.badges == "GAME" {
                self.draw_game_tile(gl, it, x, ty + 38.0, foc);
            } else if it.id.len() == 24 && it.id.starts_with("UC") && !it.th.is_empty() {
                Self::draw_tab_tile(gl, it, x, ty + 36.0, foc);
            } else if it.id.len() == 24 && it.id.starts_with("UC") {
                self.draw_chan_tile(gl, it, x, ty + 36.0, foc);
            } else if sq(it) {
                self.draw_square_tile(gl, it, x, ty + 38.0, foc);
            } else if it.short {
                self.draw_short(gl, it, x, ty + 36.0, foc);
            } else {
                self.draw_card(gl, it, x, ty + 36.0, foc, 528.0 / 720.0);
            }
        }
    }

    /// Page de recherche (mesurée sur l'appli TV) : micro + barre de saisie, bouton retour, historique ou
    /// suggestions à gauche, clavier à droite, recommandations dessous ; après la recherche, les rangées de résultats.
    pub(super) fn draw_search(&mut self, gl: &mut Gl) {
        // ouverte depuis le menu : la page glisse avec le menu qui s'ouvre (comme les autres pages)
        gl.ox = if self.search_back.is_none() { (self.arail.v * super::RAIL_SHIFT).round() } else { 0.0 };
        const BGC: Rgba = [0.059, 0.059, 0.059, 1.0];
        const SB: Rgba = [0.153, 0.153, 0.153, 1.0];
        let results = (self.sfoc == 2 || (self.sfoc == 4 && self.sfrom == 2)) && !self.sres.is_empty();
        if results {
            // rangées de résultats : la rangée sélectionnée en haut (titre à 242, cartes à 278)
            let rows = self.rows().to_vec();
            // rangée de Shorts suivie de ses vidéos (split_push) : vidéos rapprochées de 110 px, comme l'Historique
            let pitch = |i: usize| {
                let r = &rows[i];
                let near = if rows.get(i + 1).is_some_and(|n| n.title.starts_with('\u{6}')) { 110.0 } else { 0.0 };
                (if r.items.iter().all(|x| x.short) { 740.0 } else if r.items.iter().any(|x| x.id.starts_with("UC") && x.id.len() == 24) { 656.0 } else { 592.0 }) - near
            };
            let ry = self.ay.v.max(0.0);
            let base = (ry.floor() as usize).min(rows.len().saturating_sub(1));
            let cum = |i: usize| (0..i).map(pitch).sum::<f32>();
            let scroll = if rows.is_empty() { 0.0 } else { cum(base) + (ry - base as f32) * pitch(base) };
            for r in 0..rows.len() {
                let ty = 242.0 + cum(r) - scroll;
                if ty > 1100.0 {
                    break;
                }
                if ty < -800.0 {
                    continue;
                }
                let foc_row = r == self.r && self.sfoc == 2;
                Self::row_title(gl, &rows[r], 156.0, ty, foc_row);
                self.draw_row_items(gl, r, 156.0, ty, foc_row);
            }
            gl.rect(0.0, 0.0, 1920.0, 166.0, BGC);
        }
        // sélection qui glisse sur toute la page (micro, barre, historique et suggestions, clavier, retour),
        // taille et arrondi compris
        let kb = &KB[self.skm as usize];
        let show_kb = self.kbd_mode() < 2;
        let key_r = |i: usize| -> [f32; 4] {
            let (r, c) = (i / 8, i % 8);
            let (x, y) = (if c == 7 { 1230.0 } else { 746.0 + 66.0 * c as f32 }, 200.0 + 66.0 * r as f32);
            let w = if kb[i].chars().count() > 1 && !matches!(kb[i], "⌫" | "🌐") { 76.0 } else { 54.0 };
            [x - w / 2.0, y - 25.0, w, 50.0]
        };
        const KBB: [(f32, f32); 3] = [(720.0, 130.0), (864.0, 130.0), (1008.0, 174.0)];
        let bar_w = if results { 630.0 } else { 982.0 };
        let to: Option<([f32; 4], f32)> = if self.rail || self.vlisten {
            None
        } else {
            match self.sfoc {
                0 if !results && self.sli2 < self.slist().len() => Some(([166.0, 177.0 + 66.0 * self.sli2 as f32, 526.0, 50.0], 12.0)),
                1 if !results && show_kb && self.skey >= 32 => KBB.get(self.skey - 32).map(|b| ([b.0, 440.0, b.1, 50.0], 8.0)),
                1 if !results && show_kb && self.skey < kb.len() => Some((key_r(self.skey), 6.0)),
                3 => Some(([156.0, 66.0, 72.0, 72.0], 36.0)),
                4 if self.search_back.is_some() => Some(([42.0, 502.0, 72.0, 72.0], 36.0)),
                5 => Some(([246.0, 66.0, bar_w, 72.0], 36.0)),
                _ => None,
            }
        };
        // rangée du dessous (avant la sélection : elle y glisse par-dessus, vers la vidéo sélectionnée)
        if !results && !self.rows().is_empty() {
            let title = if self.sres.is_empty() { "Depuis les recherches recommandées".to_string() } else { self.sres[0].title.clone() };
            gl.text(&title, 156.0, 576.0, 30, 1, [0.87, 0.87, 0.87, 1.0], 1600.0);
            self.draw_row_items(gl, 0, 156.0, 580.0, self.sfoc == 2);
        }
        // fonds : micro, barre, boutons du clavier, retour ; puis la sélection par-dessus
        if !self.vlisten {
            gl.circle(192.0, 102.0, 36.0, SB);
        }
        gl.rrect(246.0, 66.0, bar_w, 72.0, 36.0, SB);
        if !results && show_kb {
            for b in KBB {
                gl.rrect(b.0, 440.0, b.1, 50.0, 8.0, SB);
            }
        }
        if self.search_back.is_some() {
            Self::glass(gl, 42.0, 502.0, 72.0, 72.0, 36.0);
        }
        // sélection qui glisse sur toute la page (et jusqu'à la vidéo sélectionnée, en anneau)
        let hr = if self.rail || self.vlisten { None } else { self.top_glide(gl, 3, to) };
        let ink = |a: Rgba, q: [f32; 4]| super::mix(a, BLACK, cover_k(hr, q));
        if !results {
            // historique / suggestions
            let list = self.slist();
            for (i, (s, hist)) in list.iter().enumerate() {
                let hist = *hist;
                let y = 202.0 + 66.0 * i as f32;
                let c = ink(FOC, [166.0, y - 25.0, 526.0, 50.0]);
                gl.icon(if hist { ic::HISTORY } else { ic::SEARCH }, 194.0, y, 36, false, c);
                gl.text(s, 232.0, y + 10.0, 30, 1, c, 440.0);
            }
            // clavier (masqué avec « clavier TV uniquement »)
            for (i, key) in kb.iter().enumerate().filter(|_| show_kb) {
                if key.is_empty() {
                    continue;
                }
                let (r, c) = (i / 8, i % 8);
                let (x, y) = (if c == 7 { 1230.0 } else { 746.0 + 66.0 * c as f32 }, 200.0 + 66.0 * r as f32);
                let col = ink([0.85, 0.85, 0.85, 1.0], key_r(i));
                match *key {
                    "⌫" => gl.icon(ic::BACKSPACE, x, y, 36, false, col),
                    "🌐" => gl.icon(ic::LANGUAGE, x, y, 32, false, col),
                    s => {
                        let (px, f) = if s.chars().count() > 1 { (24u16, 1u8) } else { (35, 0) };
                        let label = if s.chars().count() == 1 { s.to_uppercase() } else { s.to_owned() };
                        let w = gl.measure(&label, px, f);
                        gl.text(&label, x - w / 2.0, y + if px == 35 { 12.0 } else { 8.0 }, px, f, col, 120.0);
                    }
                }
            }
            for (i, (x, w)) in KBB.iter().enumerate().filter(|_| show_kb) {
                let label = KB_BTN[i];
                let tw = gl.measure(label, 23, 0);
                gl.text(label, x + w / 2.0 - tw / 2.0, 473.0, 23, 0, ink(TXT, [*x, 440.0, *w, 50.0]), *w);
            }
        }
        // écoute : la page s'assombrit, micro rouge qui pulse avec la voix, « Parlez maintenant » (appli TV)
        if self.vlisten {
            gl.rect(0.0, 0.0, 1920.0, 1080.0, [0.0, 0.0, 0.0, 0.62]);
        }
        // retour (recherche ouverte depuis l'accueil), micro, barre de saisie
        if self.search_back.is_some() {
            gl.icon(ic::ARROW_BACK, 78.0, 538.0, 36, false, ink(FOC, [42.0, 502.0, 72.0, 72.0]));
        }
        if self.vlisten {
            let pulse = (self.vlvl.v.clamp(0.0, 10.0) / 10.0) * 16.0;
            gl.circle(192.0, 102.0, 36.0 + pulse, [1.0, 0.0, 0.2, 0.35]);
            gl.circle(192.0, 102.0, 36.0, [1.0, 0.0, 0.2, 1.0]);
            gl.icon(ic::MIC, 192.0, 101.0, 42, true, WHITE);
        } else {
            gl.icon(ic::MIC, 192.0, 101.0, 42, false, ink(FOC, [156.0, 66.0, 72.0, 72.0]));
        }
        // barre : blanche quand elle est sélectionnée (clavier TV : OK l'ouvre)
        let bar_f = self.sfoc == 5 && !self.rail && !self.vlisten;
        let bk = cover_k(hr, [246.0, 66.0, bar_w, 72.0]);
        let tc = super::mix(FOC, BLACK, bk);
        if self.vlisten {
            let t = if self.vtext.is_empty() { "Parlez maintenant" } else { self.vtext.as_str() };
            gl.text(t, 278.0, 114.0, 36, 2, FOC, 900.0);
        } else if self.sq.is_empty() {
            // micro sélectionné : « Recherche vocale » (appli TV)
            let ph = if self.sfoc == 3 && !self.rail { "Recherche vocale" } else if self.hsearch { "Rechercher dans l'historique" } else { scope_label(self.sscope) };
            gl.text(ph, 278.0, 114.0, 36, 2, super::mix([0.35, 0.35, 0.35, 1.0], [0.4, 0.4, 0.4, 1.0], bk), 900.0);
            if bar_f && self.ime_open {
                gl.rect(280.0, 82.0, 3.0, 42.0, BLACK);
            }
        } else {
            let w = gl.text(&self.sq, 278.0, 114.0, 36, 2, tc, 900.0);
            if self.sfoc == 1 || (bar_f && self.ime_open) {
                gl.rect(280.0 + w, 82.0, 3.0, 42.0, tc);
            }
        }
        gl.ox = 0.0;
        // ouverte depuis le menu : le menu de gauche reste là (replié, ou déplié par la gauche)
        if self.search_back.is_none() {
            self.draw_rail(gl);
        }
        self.draw_toast(gl, 980.0);
        self.draw_confirm(gl);
        self.draw_deco(gl);
        // menu de l'appui long (il s'ouvre ici aussi : sans ce dessin, il restait invisible et prenait les touches)
        self.draw_menu(gl);
        gl.present(BGC);
    }

    // ---------- Shorts ----------

    pub(super) fn open_shorts(&mut self) {
        self.rail = false;
        self.reel = true;
        self.rlist.clear();
        self.ridx = 0;
        self.rfoc = 0;
        
        fetch_shorts(&self.c, None);
    }

    /// Short choisi dans une rangée : on enchaîne les autres Shorts de la rangée.
    pub(super) fn open_reel_from_row(&mut self) {
        let Some(row) = self.rows().get(self.r).cloned() else { return };
        let c = self.cols.get(self.r).copied().unwrap_or(0);
        let cur = row.items.get(c).map(|x| x.id.clone()).unwrap_or_default();
        // Shorts verticaux, et Shorts présentés en 16:9 (REEL : À regarder plus tard, rubriques)
        self.rlist = row.items.iter().filter(|x| x.short || x.badges.starts_with("REEL")).map(|x| x.id.clone()).collect();
        if self.rbadges.len() > 500 {
            self.rbadges.clear();
        }
        self.rbadges.extend(row.items.iter().filter(|x| x.short && !x.badges.is_empty()).map(|x| (x.id.clone(), x.badges.clone())));
        self.ridx = self.rlist.iter().position(|x| *x == cur).unwrap_or(0);
        self.rcont = None;
        self.reel = true;
        self.rfoc = 0;
        self.play_reel(self.ridx);
    }

    pub(super) fn play_reel(&mut self, i: usize) {
        let Some(id) = self.rlist.get(i).cloned() else { return };
        self.ridx = i;
        self.reel = true;
        self.rfoc_at = Instant::now();
        self.rload_at = Instant::now();
        self.rloop = false;
        self.rdrop = None;
        self.play(id, None);
        // la suite se résout d'avance, et le début de ses flux est préchargé (démarrage ~0,4 s plus tôt) ; on
        // recharge le fil en approchant de la fin
        if let Some(n) = self.rlist.get(i + 1).cloned() {
            match self.res.get(&n) {
                Some((r, _)) => crate::prefetch_only(r.clone()),
                None => self.resolve(n, false),
            }
        }
        if i + 3 >= self.rlist.len() {
            if let Some(c) = self.rcont.take() {
                fetch_shorts(&self.c, Some(c));
            }
        }
    }

    /// Cadre de la vidéo d'un Short (appli TV : 666×1062 à x=534, y=8), à la proportion de la vidéo.
    /// Plan vidéo de la lecture en cours : cadre des Shorts, sinon plein écran au format de la vidéo.
    pub(super) fn play_rect(&self) -> (f32, f32, f32, f32) {
        if self.reel {
            return self.reel_rect();
        }
        match self.playing_id.clone() {
            Some(id) => self.full_rect_for(&id),
            None => (0.0, 0.0, 1920.0, 1080.0),
        }
    }

    /// Plein écran sans étirer : la vidéo garde son format (bandes noires sur les côtés ou en haut et en bas) ;
    /// réglage « remplir l'écran » : agrandie jusqu'à couvrir l'écran, les bords qui dépassent sont coupés.
    pub(super) fn full_rect_for(&self, id: &str) -> (f32, f32, f32, f32) {
        let Some((r, _)) = self.res.get(id).filter(|r| r.0.w > 0 && r.0.h > 0) else { return (0.0, 0.0, 1920.0, 1080.0) };
        let ratio = r.w as f32 / r.h as f32;
        if (ratio - 16.0 / 9.0).abs() < 0.03 {
            return (0.0, 0.0, 1920.0, 1080.0);
        }
        if self.pref("zoom") == "1" {
            return if ratio < 16.0 / 9.0 {
                let h = (1920.0 / ratio).round();
                (0.0, (1080.0 - h) / 2.0, 1920.0, h)
            } else {
                let w = (1080.0 * ratio).round();
                ((1920.0 - w) / 2.0, 0.0, w, 1080.0)
            };
        }
        if ratio < 16.0 / 9.0 {
            let w = (1080.0 * ratio).round();
            ((1920.0 - w) / 2.0, 0.0, w, 1080.0)
        } else {
            let h = (1920.0 / ratio).round();
            (0.0, (1080.0 - h) / 2.0, 1920.0, h)
        }
    }

    /// Short affiché : celui de la liste (pendant son chargement, la vidéo précédente est encore « en cours »).
    pub(super) fn reel_id(&self) -> String {
        self.rlist.get(self.ridx).cloned().or_else(|| self.playing_id.clone()).unwrap_or_default()
    }

    /// Short chargé et sa première image affichée.
    pub(super) fn reel_ready(&self) -> bool {
        self.playing.is_some() && self.playing_id.as_deref() == Some(self.reel_id().as_str()) && (crate::video_ready() || self.rloop)
    }

    /// Short suivant (défilement automatique) avec un panneau ouvert : son contenu suit la nouvelle vidéo.
    pub(super) fn reel_refresh(&mut self, id: &str) {
        self.menu = None;
        // réponses à un commentaire du Short précédent : retour à la liste des commentaires (du nouveau Short)
        if self.panel == 7 {
            while let Some((p, _)) = self.pstack.pop() {
                if p == 2 {
                    break;
                }
            }
            self.panel = 2;
            self.creplies_for.clear();
            self.creplies.clear();
            self.crwrap.clear();
            self.cowrap.clear();
        }
        if self.panel == 2 {
            self.comments.clear();
            self.cwrap.clear();
            self.cnext = None;
            self.comments_for = Some(id.to_owned());
            self.cload = true;
            self.pfocus = 0;
            self.apan.snap(0.0);
            fetch_comments(&self.c, id, None);
        }
        if matches!(self.panel, 3 | 5) {
            self.desc_wrap.clear();
            self.pscroll = 0;
        }
        if self.sheet == 12 {
            let b = self.sheet_back;
            self.open_save(b);
            self.spls_for = id.to_owned();
        }
        if matches!(self.sheet, 1 | 7 | 8) {
            fetch_cc_list(&self.c, id);
        }
        // sous-menus Sous-titres / Piste audio : sur « Désactivés » / la piste jouée du nouveau Short
        if self.sheet == 1 {
            self.sheet_i = 0;
        }
        self.sync_track_sel();
    }

    /// Menu « Piste audio » ouvert : le choix se place sur la piste jouée (Short suivant, pistes arrivées après).
    pub(super) fn sync_track_sel(&mut self) {
        if self.sheet == 8 {
            let cur = self.cur_track();
            self.sheet_i = self.menu_tracks().iter().position(|x| x.0 == cur).unwrap_or(0);
        }
    }

    /// Cadre d'un Short (appli TV) : 1062 px de haut, bord droit à x 1200, largeur au format de la vidéo
    /// (666 au plus) ; vidéo plus large : bandes noires en haut et en bas.
    pub(super) fn reel_rect(&self) -> (f32, f32, f32, f32) {
        let id = self.reel_id();
        let ratio = self.res.get(&id).filter(|r| r.0.h > 0).map(|r| r.0.w as f32 / r.0.h as f32).unwrap_or(9.0 / 16.0);
        let w = (1062.0 * ratio).min(666.0).round();
        let h = (w / ratio).min(1062.0).round();
        (1200.0 - w, 8.0 + ((1062.0 - h) / 2.0).round(), w, h)
    }

    pub(super) fn exit_reel(&mut self) {
        self.reel = false;
        self.panel = 0;
        self.pstack.clear();
        self.sheet = 0;
        self.menu = None;
        self.stop_playing();
        self.pending_play = None;
        self.replay = None;
        crate::jv::vr(0, 0, 1920, 1080, 0);
    }

    /// Fin d'un Short : défilement automatique → Short suivant ; sinon il reprend au début, sur place
    /// (l'interface — commentaires, menu Plus, fenêtre ouverte — reste comme elle est).
    pub(super) fn reel_ended(&mut self) {
        if self.pref("reel_auto") == "1" && self.ridx + 1 < self.rlist.len() && self.rdrop.is_none() {
            self.reel_keep = self.panel != 0 || self.sheet != 0;
            self.play_reel(self.ridx + 1);
            return;
        }
        if crate::play_seek(0) {
            self.paused = false;
            self.ended = false;
            self.rloop = true;
        } else if let Some(id) = self.rlist.get(self.ridx).cloned() {
            self.play(id, None);
        }
    }

    /// Couleurs du fond d'un Short : couleur du Short au centre, bords assombris (×0,62, mesuré).
    fn reel_cols(&self) -> (Rgba, Rgba) {
        let id = self.reel_id();
        let base = self.tcol.get(&format!("s/{id}")).copied().unwrap_or([0.27, 0.22, 0.17, 1.0]);
        let col: Rgba = [base[0] * 0.65, base[1] * 0.65, base[2] * 0.65, 1.0];
        (col, [col[0] * 0.62, col[1] * 0.62, col[2] * 0.62, 1.0])
    }

    /// Fond uni quand la colonne de droite ou un panneau a la main (appli TV : 15 + 1/6 de la couleur).
    pub(super) fn reel_flat(&self) -> Rgba {
        let (col, _) = self.reel_cols();
        super::mix(col, [0.059, 0.059, 0.059, 1.0], 0.83)
    }

    /// Ligne « S'abonner » : chaîne pas encore suivie (ou suivie depuis ce Short : « Abonné »).
    fn reel_sub_shown(&self) -> bool {
        let id = self.reel_id();
        self.info.as_ref().is_some_and(|i| i.id == id && !i.own)
    }

    /// État de la cloche de la chaîne du Short (« all », « perso », « none » ; vide : inconnu).
    fn reel_notif(&self) -> String {
        let id = self.notif_key();
        self.rnotif.as_ref().filter(|n| n.0 == id).map(|n| n.1.clone()).unwrap_or_default()
    }

    /// Clé de la cloche affichée : le Short en cours, sinon la chaîne de la page ouverte.
    fn notif_key(&self) -> String {
        if self.reel {
            self.reel_id()
        } else {
            self.chan.as_ref().map(|c| c.id.clone()).unwrap_or_default()
        }
    }

    /// Menu du bouton « Abonné » : notifications ou désabonnement (sans confirmation : le menu en tient lieu).
    fn key_drop(&mut self, k: i32) {
        let Some(i) = self.rdrop else { return };
        match k {
            19 => self.rdrop = Some(i.saturating_sub(1)),
            20 => self.rdrop = Some((i + 1).min(3)),
            4 | 111 | 21 | 22 => self.rdrop = None,
            23 | 66 | 96 => {
                self.rdrop = None;
                let id = self.notif_key();
                let (ch, subbed) = if self.reel {
                    (self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default(), self.info.as_ref().is_some_and(|x| x.subbed))
                } else {
                    (self.chan.as_ref().map(|c| c.id.clone()).unwrap_or_default(), self.chan.as_ref().is_some_and(|c| c.subbed))
                };
                if i == 3 {
                    self.rnotif = None;
                    self.rnotif_asked.clear();
                    if subbed {
                        self.do_toggle_sub(&ch);
                    }
                    return;
                }
                let kind = ["all", "perso", "none"][i];
                let tok = self.rnotif.as_ref().filter(|n| n.0 == id).and_then(|n| n.2.iter().find(|o| o.0 == kind).map(|o| o.1.clone()));
                match tok {
                    Some(t) => {
                        if let Some(n) = self.rnotif.as_mut() {
                            n.1 = kind.to_owned();
                        }
                        let msg = ["Notifications : toutes", "Notifications : personnalisées", "Notifications : aucune"][i];
                        menu_act(&self.c, format!("/v1/notif_set?p={}", enc(&t)), Some(msg.into()));
                    }
                    None => self.toast("Notifications : indisponibles (session web)"),
                }
            }
            _ => {}
        }
    }

    /// Menu déroulant du bouton « Abonné », au-dessus de la ligne (comme le menu de l'appli web).
    fn draw_drop(&self, gl: &mut Gl, row_top: f32) {
        self.draw_drop_at(gl, PX0, row_top - (72.0 * 4.0 + 16.0) - 12.0);
    }

    /// Panneau « Notifications » de la page de chaîne (appli TV, mesuré) : cadre 680×1005 à droite sur la page
    /// assombrie, titre, texte d'explication, cartes 610×89 (blanche sous la sélection), coche sur le choix actuel.
    fn draw_notif_panel(&self, gl: &mut Gl) {
        let Some(sel) = self.rdrop else { return };
        gl.rect(0.0, 0.0, 1920.0, 1080.0, [0.0, 0.0, 0.0, 0.88]);
        gl.rrect(1201.0, 37.0, 680.0, 1005.0, 32.0, [0.094, 0.094, 0.094, 1.0]);
        gl.text("Notifications", 1237.0, 107.0, 36, 2, FOC, 610.0);
        let expl = "Vous recevrez une notification dans l'application mobile ou sur YouTube.com selon vos paramètres de compte";
        for (i, l) in wrap(gl, expl, 28, 0, 610.0, 3).iter().enumerate() {
            gl.text(l, 1237.0, 150.0 + 42.0 * i as f32, 28, 0, TXT, 610.0);
        }
        let cur = self.reel_notif();
        let items = [(ic::NOTIFICATIONS_ACTIVE, "Toutes", "all"), (ic::NOTIFICATIONS, "Personnalisées", "perso"), (ic::NOTIFICATIONS_OFF, "Aucune", "none"), (ic::PERSON_REMOVE, "Se désabonner", "")];
        for k in 0..items.len() {
            gl.rrect(1237.0, 282.0 + 102.5 * k as f32, 610.0, 89.0, 16.0, [0.184, 0.184, 0.184, 1.0]);
        }
        let hl = self.blk(gl, &self.gpop, &self.gpopr, 6, None, Some(([1237.0, 282.0 + 102.5 * sel as f32, 610.0, 89.0], 16.0, 1.0)));
        for (k, (icon, label, kind)) in items.iter().enumerate() {
            let y = 282.0 + 102.5 * k as f32;
            let c = super::mix(FOC, INK, cover_k(hl.map(|h| h.0), [1237.0, y, 610.0, 89.0]));
            gl.icon(*icon, 1287.0, y + 44.5, 36, false, c);
            gl.text(label, 1332.0, y + 55.0, 30, 1, c, 420.0);
            if !kind.is_empty() && *kind == cur {
                gl.icon(ic::CHECK, 1806.0, y + 44.5, 36, false, c);
            }
        }
    }

    /// Panneau « À propos » de la chaîne (appli TV, mesuré) : Description, puis « Plus d'infos » (date
    /// d'inscription, abonnés, vidéos, vues), dans le même cadre que les notifications.
    fn draw_chan_about(&self, gl: &mut Gl, k: &Chan) {
        gl.rect(0.0, 0.0, 1920.0, 1080.0, [0.0, 0.0, 0.0, 0.88]);
        gl.rrect(1201.0, 37.0, 680.0, 1005.0, 32.0, [0.094, 0.094, 0.094, 1.0]);
        gl.text("Description", 1237.0, 107.0, 36, 2, FOC, 610.0);
        let mut y = 186.0;
        for para in k.desc.split('⏎') {
            for l in wrap(gl, para.trim(), 28, 0, 610.0, 12) {
                if y > 700.0 {
                    break;
                }
                gl.text(&l, 1237.0, y, 28, 0, FOC, 610.0);
                y += 40.0;
            }
        }
        y += 43.0;
        gl.text("Plus d'infos", 1237.0, y, 36, 2, FOC, 610.0);
        y += 80.0;
        let mut info: Vec<(u32, String)> = vec![];
        if !k.joined.is_empty() {
            info.push((ic::INFO, format!("Actif depuis le {}", k.joined)));
        }
        if !k.subs_txt.is_empty() {
            info.push((ic::RECORD_VOICE_OVER, k.subs_txt.clone()));
        }
        if k.videos > 0 {
            info.push((ic::SMART_DISPLAY, format!("{} vidéos", grouped(k.videos))));
        }
        if k.views > 0 {
            info.push((ic::TRENDING_UP, format!("{} vues", grouped(k.views))));
        }
        for (icon, t) in info {
            gl.icon(icon, 1254.0, y - 11.0, 36, false, FOC);
            gl.text(&t, 1296.0, y, 30, 0, FOC, 560.0);
            y += 67.0;
        }
    }

    fn draw_drop_at(&self, gl: &mut Gl, x: f32, y: f32) {
        let Some(sel) = self.rdrop else { return };
        let cur = self.reel_notif();
        let items = [(ic::NOTIFICATIONS_ACTIVE, "Toutes", "all"), (ic::NOTIFICATIONS, "Personnalisées", "perso"), (ic::NOTIFICATIONS_OFF, "Aucune", "none"), (ic::PERSON_REMOVE, "Se désabonner", "")];
        let (w, ih) = (430.0, 72.0);
        let h = ih * 4.0 + 16.0;
        gl.rrect(x, y, w, h, 18.0, [0.13, 0.13, 0.13, 0.98]);
        let hl = self.blk(gl, &self.gpop, &self.gpopr, 5, None, Some(([x + 8.0, y + 8.0 + ih * sel as f32, w - 16.0, ih], 12.0, 1.0)));
        for (k, (icon, label, kind)) in items.iter().enumerate() {
            let iy = y + 8.0 + ih * k as f32;
            let c = super::mix(FOC, INK, cover_k(hl.map(|h| h.0), [x + 8.0, iy, w - 16.0, ih]));
            gl.icon(*icon, x + 48.0, iy + ih / 2.0, 36, false, c);
            gl.text(label, x + 88.0, iy + ih / 2.0 + 10.0, 28, 1, c, w - 150.0);
            if !kind.is_empty() && *kind == cur {
                gl.icon(ic::CHECK, x + w - 44.0, iy + ih / 2.0, 34, false, c);
            }
        }
    }

    /// Touches des Shorts (appli TV) : vidéo sélectionnée (contour) : haut/bas = Short précédent/suivant,
    /// OK = pause, droite = J'aime, gauche = pause + menu ; colonne de droite : boutons (1 J'aime,
    /// 2 commentaires, 3 défilement automatique, 4 plus), puis vers le haut 5 S'abonner, 6 chaîne, 7 titre (fiche).
    /// Menu ouvert (arrivée par « Shorts ») : Short en pause, droite/OK y entre.
    pub(super) fn key_reel(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        let now = Instant::now();
        if self.rail {
            match k {
                19 | 20 => {
                    let o = self.rail_order();
                    let p = o.iter().position(|x| *x == self.ri).unwrap_or(0);
                    if k == 19 && p == 0 {
                        return true;
                    }
                    let ni = o[if k == 19 { p - 1 } else { (p + 1).min(o.len() - 1) }];
                    if ni != self.ri {
                        // autre section : on quitte les Shorts, sa page s'affiche au survol
                        self.exit_reel();
                        self.from_reel = true;
                        self.rail = true;
                        self.ri = ni;
                        self.rail_hover = Some(now);
                    }
                }
                22 | 23 | 66 | 96 | 85 | 126 => {
                    self.rail = false;
                    self.rfoc = 0;
                    self.rfoc_at = now;
                    if self.paused {
                        self.paused = crate::play_pause();
                    }
                }
                4 | 111 => {
                    self.exit_reel();
                    self.rail = true;
                }
                _ => {}
            }
            return true;
        }
        if self.rdrop.is_some() {
            self.key_drop(k);
            return true;
        }
        let sub = self.reel_sub_shown();
        match k {
            4 | 111 if self.rfoc > 0 => {
                self.rfoc = 0;
                self.rfoc_at = now;
            }
            4 | 111 => self.exit_reel(),
            85 | 126 | 127 => self.paused = crate::play_pause(),
            19 if self.rfoc == 0 => {
                if self.ridx > 0 {
                    self.play_reel(self.ridx - 1);
                }
            }
            20 if self.rfoc == 0 => {
                if self.ridx + 1 < self.rlist.len() {
                    self.play_reel(self.ridx + 1);
                }
            }
            21 if self.rfoc == 0 => {
                if !self.paused && self.playing.is_some() {
                    self.paused = crate::play_pause();
                }
                self.rail = true;
                self.rail_acct = false;
                self.ri = 2;
            }
            21 if self.rfoc == 1 || self.rfoc >= 5 => {
                self.rfoc = 0;
                self.rfoc_at = now;
            }
            21 => self.rfoc -= 1,
            22 if self.rfoc == 0 => self.rfoc = 1,
            22 if self.rfoc < 4 => self.rfoc += 1,
            19 if self.rfoc <= 4 => self.rfoc = if sub { 5 } else { 6 },
            19 if self.rfoc < 7 => self.rfoc += 1,
            20 if self.rfoc == 7 => self.rfoc = 6,
            20 if self.rfoc == 6 && sub => self.rfoc = 5,
            20 if self.rfoc >= 5 => self.rfoc = 1,
            _ if ok => match self.rfoc {
                0 => {
                    if self.playing.is_some() {
                        self.paused = crate::play_pause();
                    }
                }
                1 => self.toggle_rate("like"),
                2 => self.open_panel(2),
                3 => {
                    let on = self.pref("reel_auto") != "1";
                    self.set_pref("reel_auto", if on { "1" } else { "0" });
                    self.toast(if on { "Défilement automatique activé" } else { "Défilement automatique désactivé" });
                }
                4 => {
                    // « Plus » : sous-titres demandés à la première ouverture
                    if self.cc_tracks.is_empty() {
                        if let Some(id) = self.playing_id.clone() {
                            fetch_cc_list(&self.c, &id);
                        }
                    }
                    self.sheet = 7;
                    self.sheet_i = 0;
                    self.sheet_back = None;
                }
                5 => {
                    let ch = self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default();
                    if self.info.as_ref().is_some_and(|i| i.subbed) {
                        // abonné : menu des notifications (état actuel sélectionné)
                        let cur = self.reel_notif();
                        self.rdrop = Some(match cur.as_str() {
                            "all" => 0,
                            "none" => 2,
                            _ => 1,
                        });
                    } else {
                        self.rsub = Some(self.reel_id());
                        self.toggle_sub(&ch);
                        self.rnotif_asked.clear();
                    }
                }
                6 => {
                    // page de la chaîne ; Retour revient sur ce Short (pas à l'accueil)
                    let ch = self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default();
                    if !ch.is_empty() {
                        self.chan_reel = true;
                        self.exit_reel();
                        self.open_channel(&ch);
                    }
                }
                _ => self.open_panel(5),
            },
            _ => {}
        }
        true
    }

    /// Lecteur de Shorts (appli TV, mesuré) : vidéo dans un cadre arrondi (bord droit à 1200), contour de
    /// 9 px blanc 3 s puis gris quand elle est sélectionnée ; fond de la couleur du Short, bords assombris, uni
    /// et sombre quand la colonne de droite a la main ; à droite, de bas en haut : boutons (J'aime,
    /// commentaires, défilement automatique, plus), S'abonner, chaîne, titre ; cartes translucides, blanche sous
    /// la sélection. Chargement : miniature du Short, squelette à droite (plus d'écran plein « Chargement »).
    pub(super) fn draw_reel(&mut self, gl: &mut Gl) {
        // arrivée par le menu : la première image s'affiche, puis pause jusqu'à ce qu'on entre dans les Shorts
        if self.rail && !self.paused && self.playing.is_some() && crate::video_ready() {
            self.paused = crate::play_pause();
        }
        let id = self.reel_id();
        if self.rloop && crate::video_ready() {
            self.rloop = false;
        }
        let ready = self.reel_ready();
        let acts = !self.rail && (self.rfoc > 0 || self.panel != 0 || self.sheet != 0 || self.menu.is_some());
        let (col, dark) = self.reel_cols();
        let (vx, vy, vw, vh) = self.reel_rect();
        let (fx, fy, fw, fh, fr) = (vx, 8.0, vw, 1062.0, 16.0);
        // fond hors du cadre ; coins arrondis par un anneau de la couleur du fond
        if acts {
            let f = self.reel_flat();
            gl.rect(0.0, 0.0, fx, 1080.0, f);
            gl.rect(fx + fw, 0.0, 1920.0 - fx - fw, 1080.0, f);
            gl.rect(fx, 0.0, fw, fy, f);
            gl.rect(fx, fy + fh, fw, 1080.0 - fy - fh, f);
            gl.ring(fx - fr, fy - fr, fw + 2.0 * fr, fh + 2.0 * fr, 2.0 * fr, fr, f);
        } else {
            gl.hgrad(0.0, 0.0, 420.0, 1080.0, dark, col);
            gl.rect(420.0, 0.0, fx - 420.0, 1080.0, col);
            gl.rect(fx + fw, 0.0, 1500.0 - fx - fw, 1080.0, col);
            gl.hgrad(1500.0, 0.0, 420.0, 1080.0, col, dark);
            gl.rect(fx, 0.0, fw, fy, col);
            gl.rect(fx, fy + fh, fw, 1080.0 - fy - fh, col);
            gl.ring(fx - fr, fy - fr, fw + 2.0 * fr, fh + 2.0 * fr, 2.0 * fr, fr, col);
        }
        if ready {
            // bandes noires si la vidéo est plus large que le cadre
            gl.rect(fx, fy, fw, (vy - fy).max(0.0), BLACK);
            gl.rect(fx, vy + vh, fw, (fy + fh - vy - vh).max(0.0), BLACK);
        } else {
            // chargement : première image du Short (sa miniature, comme l'appli TV) recadrée au format du cadre ;
            // sinon cadre noir (pas de roue)
            gl.rrect(fx, fy, fw, fh, fr, BLACK);
            if let Some(&t) = self.tex.get(&format!("s/{id}")) {
                // miniature 2:3 (340×510) → cadre plus étroit : on coupe les côtés
                let r = (fw / fh) / (340.0 / 510.0);
                let (u0, u1) = if r < 1.0 { ((1.0 - r) / 2.0, (1.0 + r) / 2.0) } else { (0.0, 1.0) };
                gl.rimage_uv(t, fx, fy, fw, fh, fr, [u0, 0.0, u1, 1.0]);
            }
            // roue de chargement de YouTube au centre du cadre
            spinner(gl, fx + fw / 2.0, fy + fh / 2.0, 32.0, 6.0);
        }
        // contour : blanc les 3 premières secondes, puis gris (blanc à 28 %)
        if self.rfoc == 0 && !self.rail && self.panel == 0 && self.sheet == 0 {
            let t = self.rfoc_at.elapsed().as_secs_f32();
            let a = 0.28 + 0.72 * (1.0 - ((t - 3.0) / 0.3).clamp(0.0, 1.0));
            gl.ring(fx - 9.0, fy - 9.0, fw + 18.0, fh + 18.0, fr + 9.0, 9.0, [1.0, 1.0, 1.0, a]);
        }
        if ready && self.paused && !self.rail {
            Self::glass(gl, fx + fw / 2.0 - 48.0, fy + fh / 2.0 - 48.0, 96.0, 96.0, 48.0);
            gl.icon(ic::PLAY_ARROW, fx + fw / 2.0, fy + fh / 2.0, 56, true, WHITE);
        }
        // sous-titres, dans le cadre
        if ready && self.cc_sel.is_some() && !self.cues.is_empty() {
            let t = crate::play_pos_ms().unwrap_or(0);
            let lines: Vec<String> = self.cues.iter().filter(|c| c.0 <= t && t < c.0 + c.1).flat_map(|c| c.2.split(" ⏎ ").map(str::to_owned).collect::<Vec<_>>()).collect();
            let lines: Vec<String> = lines.iter().flat_map(|l| wrap(gl, l, 30, 1, fw - 60.0, 3)).collect();
            let n = lines.len().min(3);
            for (i, l) in lines.iter().rev().take(3).rev().enumerate() {
                let w = gl.measure(l, 30, 1).min(fw - 60.0);
                let y = fy + fh - 120.0 - 46.0 * (n - 1 - i) as f32;
                gl.rect(fx + fw / 2.0 - w / 2.0 - 10.0, y - 34.0, w + 20.0, 46.0, [0.03, 0.03, 0.03, 0.75]);
                gl.text(l, fx + fw / 2.0 - w / 2.0, y, 30, 1, WHITE, fw - 60.0);
            }
        }
        if self.panel != 0 {
            self.draw_panel(gl, 1.0);
        } else if self.sheet != 0 {
            self.draw_sheet(gl);
        } else {
            self.draw_reel_side(gl, &id, acts);
        }
        if self.geek && ready {
            self.draw_geek(gl);
        }
        // menu de gauche par-dessus le Short (voile sombre vers la gauche, mesuré : opaque au bord, nul à 530)
        let t = self.arail.v;
        if t > 0.01 {
            gl.alpha = t;
            gl.hgrad(0.0, 0.0, 530.0, 1080.0, [0.059, 0.059, 0.059, 1.0], [0.059, 0.059, 0.059, 0.0]);
            gl.alpha = 1.0;
            self.draw_rail(gl);
        }
        if self.menu.is_some() {
            self.draw_menu(gl);
        }
        self.draw_toast(gl, 980.0);
        self.draw_confirm(gl);
        gl.present([0.0; 4]);
    }

    /// Colonne de droite des Shorts, ancrée en bas : boutons (y 948), S'abonner (cartes de 88, 12 d'écart),
    /// chaîne, puis titre (48 px par ligne, 3 lignes au plus).
    fn draw_reel_side(&mut self, gl: &mut Gl, id: &str, acts: bool) {
        const CARD: Rgba = [1.0, 1.0, 1.0, 0.1];
        let info = self.info.clone().filter(|i| i.id == id);
        // titre : la fiche, sinon la carte d'où vient le Short (connu avant la fin du chargement)
        let title = info.as_ref().map(|i| i.title.clone()).filter(|t| !t.is_empty()).or_else(|| self.find_item(id).map(|x| x.title).filter(|t| !t.is_empty())).unwrap_or_default();
        let sub = self.reel_sub_shown();
        // squelette (gris qui pulse) tant que la fiche du Short n'est pas arrivée
        let k = 0.5 + 0.5 * ((super::now_ms() % 1_400_000) as f32 / 1000.0 * std::f32::consts::TAU / 1.4).sin();
        let sk: Rgba = [1.0, 1.0, 1.0, 0.10 + 0.06 * k];
        // disposition : S'abonner (5), chaîne (6), titre (7), boutons ronds (1 à 4)
        let mut top = 810.0;
        let r5 = sub.then(|| [PX0, top, PW, 88.0]);
        if sub {
            top -= 102.0;
        }
        let r6 = [PX0, top, PW, 88.0];
        let bottom = top - 13.0;
        let lines = if title.is_empty() { vec![] } else { wrap(gl, &title, 32, 2, 564.0, 3) };
        let n = lines.len().max(1);
        let r7 = (!title.is_empty()).then(|| [PX0, bottom - 90.0 - 48.0 * (n - 1) as f32, PW, 90.0 + 48.0 * (n - 1) as f32]);
        const BX: [f32; 4] = [1304.0, 1400.0, 1496.0, 1592.0];
        let rb = |b: usize| [BX[b] - 36.0, 912.0, 72.0, 72.0];
        // fonds des boutons (commandes affichées), puis la sélection blanche qui glisse d'un bouton à l'autre
        if acts {
            for r in [r5, Some(r6), r7].into_iter().flatten() {
                gl.rrect(r[0], r[1], r[2], r[3], 16.0, CARD);
            }
            for &x in &BX {
                gl.circle(x, 948.0, 36.0, CARD);
            }
        }
        let foc = if self.rdrop.is_some() { 5 } else { self.rfoc };
        let tgt = match foc {
            1..=4 => Some((rb(foc - 1), 36.0)),
            5 => r5.map(|r| (r, 16.0)),
            6 => Some((r6, 16.0)),
            7 => r7.map(|r| (r, 16.0)),
            _ => None,
        };
        let hl = match tgt.filter(|_| !self.rail) {
            Some((q, rad)) => {
                let g = self.gsbtn.get(1, q);
                let rr = self.gsbtnr.get(1, [rad, 0.0, 0.0, 0.0])[0];
                gl.rrect(g[0], g[1], g[2], g[3], rr.min(g[3] / 2.0), FOC);
                Some(g)
            }
            None => {
                self.gsbtn.reset();
                self.gsbtnr.reset();
                None
            }
        };
        let ink = |r: [f32; 4]| super::mix(FOC, INK, cover_k(hl, r));
        let mut drop_at = None;
        if let Some(r) = r5 {
            let i = info.as_ref().unwrap();
            let subbed = i.subbed;
            // état des notifications demandé une fois par Short (abonné seulement)
            if subbed && self.rnotif_asked != id {
                self.rnotif_asked = id.to_owned();
                fetch_notif(&self.c, id, self.web_cookie.clone());
            }
            let c = ink(r);
            let bell = match self.reel_notif().as_str() {
                "all" => ic::NOTIFICATIONS_ACTIVE,
                "none" => ic::NOTIFICATIONS_OFF,
                _ => ic::NOTIFICATIONS,
            };
            gl.icon(if subbed { bell } else { ic::ADD }, 1304.0, r[1] + 44.0, 36, false, c);
            gl.text(if subbed { "Abonné" } else { "S'abonner" }, 1350.0, r[1] + 54.0, 28, 1, c, 480.0);
            drop_at = Some(r[1]);
        }
        match &info {
            Some(i) => {
                let c = ink(r6);
                self.want_avatar(&i.ch);
                self.avatar(gl, &i.ch, &i.ch_name, 1278.0, top + 17.0, 54.0);
                let h = if i.handle.is_empty() { i.ch_name.clone() } else { i.handle.clone() };
                gl.text(&h, 1350.0, top + 54.0, 28, 1, c, 490.0);
            }
            None => {
                gl.circle(1305.0, top + 44.0, 27.0, sk);
                gl.rrect(1350.0, top + 32.0, 260.0, 26.0, 8.0, sk);
            }
        }
        match r7 {
            None => {
                gl.rrect(1278.0, bottom - 116.0, 540.0, 32.0, 8.0, sk);
                gl.rrect(1278.0, bottom - 68.0, 360.0, 32.0, 8.0, sk);
            }
            Some(r) => {
                let c = ink(r);
                for (k, l) in lines.iter().enumerate() {
                    gl.text(l, 1278.0, bottom - 33.0 - 48.0 * (n - 1 - k) as f32, 32, 2, c, 564.0);
                }
                // son doublé automatiquement par YouTube : étiquette au-dessus du titre (appli TV)
                let mut ey = r[1] - 26.0;
                if self.res.get(id).is_some_and(|r| r.0.adub) {
                    gl.icon(ic::LANGUAGE, PX0 + 14.0, ey, 28, false, TXT);
                    gl.text("Doublée automatiquement", PX0 + 38.0, ey + 9.0, 24, 1, TXT, 500.0);
                    ey -= 46.0;
                }
                // étiquettes de la carte (« Nouveauté »…), comme sur les miniatures
                if let Some(b) = self.rbadges.get(id).filter(|_| self.pref("c_badge") != "0") {
                    // alignées sur le bord gauche du bouton du titre
                    let mut bx = PX0;
                    for s in b.split(',').filter(|s| !s.is_empty()) {
                        let bw = gl.measure(s, 23, 1) + 16.0;
                        gl.rrect(bx, ey - 16.0, bw, 32.0, 6.0, [0.945, 0.945, 0.945, 1.0]);
                        gl.text(s, bx + 8.0, ey + 8.0, 23, 1, BLACK, bw);
                        bx += bw + 10.0;
                    }
                }
            }
        }
        // boutons : J'aime, commentaires, défilement automatique (à la place du Remix de l'appli TV), plus
        let liked = info.as_ref().is_some_and(|i| i.rating == "like");
        let auto = self.pref("reel_auto") == "1";
        for (b, (x, icon)) in [(BX[0], ic::FAVORITE), (BX[1], ic::CHAT), (BX[2], ic::ARROW_UPWARD), (BX[3], ic::MORE_VERT)].iter().enumerate() {
            let kf = cover_k(hl, rb(b));
            let bg = if kf > 0.5 {
                FOC
            } else if acts {
                super::mix(self.reel_flat(), [1.0, 1.0, 1.0, 1.0], 0.1)
            } else {
                self.reel_cols().0
            };
            let fg = super::mix(FOC, BLACK, kf);
            gl.icon(*icon, *x, 948.0, 36, b == 0 && liked, fg);
            if b == 2 && !auto {
                // désactivé : flèche barrée (trait détouré de la couleur du fond pour rester lisible)
                if bg[3] > 0.0 {
                    gl.line((x - 15.0, 933.0), (x + 15.0, 963.0), 7.0, bg);
                }
                gl.line((x - 15.0, 933.0), (x + 15.0, 963.0), 3.5, fg);
            }
            if self.rfoc == b + 1 {
                let l = match b {
                    0 => info.as_ref().map(|i| count(i.likes)).unwrap_or_else(|| "J'aime".into()),
                    1 => info.as_ref().filter(|i| i.comments > 0).map(|i| count(i.comments)).unwrap_or_else(|| "Commentaires".into()),
                    2 => if auto { "Défilement auto : activé" } else { "Défilement auto : désactivé" }.into(),
                    _ => "Plus".into(),
                };
                let w = gl.measure(&l, 22, 1);
                let lx = (x - w / 2.0).max(1262.0);
                gl.text(&l, lx, 1021.0, 22, 1, FOC, 400.0);
            }
        }
        if let Some(t) = drop_at {
            self.draw_drop(gl, t);
        }
    }

    /// Rubrique du menu (Jeux vidéo, Musique, En direct…) : page de l'appli TV, comme la Bibliothèque.
    pub(super) fn open_topic(&mut self, b: &str) {
        self.tab = 4;
        self.chan_tab_ret = None;
        self.rail = false;
        self.hbar = 0;
        // l'historique change à chaque vidéo regardée : frais 30 s seulement. Plus vieux : affiché tout de suite
        // quand même (pas de squelette), puis remplacé par la version rechargée, sélection gardée
        let keep = Duration::from_secs(if b == "FEhistory" { 30 } else { 300 });
        match self.pcache.get(b).filter(|x| x.0.elapsed() < Duration::from_secs(6 * 3600)) {
            Some((t, p)) => {
                let stale = t.elapsed() >= keep;
                self.lstack = vec![p.clone()];
                if stale {
                    self.reval.insert(b.to_owned());
                    fetch_page(&self.c, b, self.web_cookie.clone());
                }
            }
            None => {
                self.lstack = vec![LPage { b: b.into(), loading: true, ..Default::default() }];
                // déjà demandée par le préchargement : sa réponse remplira cette page
                if !self.prefetch.contains(b) {
                    fetch_page(&self.c, b, self.web_cookie.clone());
                }
            }
        }
        self.reset_focus();
    }

    pub(super) fn open_library(&mut self) {
        self.tab = 4;
        self.chan_tab_ret = None;
        self.rail = false;
        // pile vide ou partie d'une rubrique (Historique, Podcasts…) : page de la Bibliothèque neuve (sinon la
        // réponse ne trouvait pas sa page et l'écran restait sur la rubrique, cache de plus de 5 min)
        if self.lstack.first().is_none_or(|p| p.b != "FElibrary") {
            self.lstack = vec![LPage { b: "FElibrary".into(), loading: true, ..Default::default() }];
        }
        self.lstack.truncate(1);
        match self.pcache.get("FElibrary").filter(|x| x.0.elapsed() < Duration::from_secs(6 * 3600)) {
            Some((t, p)) => {
                let stale = t.elapsed() >= Duration::from_secs(300);
                self.lstack = vec![p.clone()];
                if stale {
                    self.reval.insert("FElibrary".to_owned());
                    fetch_page(&self.c, "FElibrary", None);
                }
            }
            None if self.prefetch.contains("FElibrary") => {}
            None => fetch_page(&self.c, "FElibrary", None),
        }
        self.reset_focus();
    }

    /// Ouvre une page de la Bibliothèque (Historique, À regarder plus tard, playlist…) par-dessus la courante.
    fn push_page(&mut self, b: &str) {
        let (r, cols) = (self.r, self.cols.clone());
        if let Some(p) = self.lstack.last_mut() {
            p.r = r;
            p.cols = cols;
        }
        let pre = self.cur().filter(|x| x.id == b).cloned();
        self.plbtn = 0;
        self.pl_loop = false;
        note_mix_seed(b, &pre);
        self.lstack.push(LPage { b: b.into(), loading: true, pre, ..Default::default() });
        fetch_page(&self.c, b, self.web_cookie.clone());
        self.reset_focus();
    }

    /// Page Historique affichée (section du menu ou depuis la Bibliothèque).
    fn on_history(&self) -> bool {
        self.tab == 4 && self.lstack.last().is_some_and(|p| p.b == "FEhistory")
    }

    /// Rubrique du menu (Jeux vidéo, Podcasts, En direct…) : micro et barre « Rechercher » en haut, comme l'accueil.
    pub(super) fn on_topic(&self) -> bool {
        self.tab == 4
            && self.lstack.len() == 1
            && self.chan_tab_ret.is_none()
            && self.lstack.first().is_some_and(|p| {
                // À regarder plus tard et Playlists (menu de gauche) : barre de recherche dans la liste
                (p.chips.is_empty() && (p.b == "FEplaylist_aggregation" || p.b.starts_with("FEmy_youtube~")))
                    || (!matches!(p.b.as_str(), "FElibrary" | "FEhistory" | "FEplaylist_aggregation") && !p.b.starts_with("VL") && !p.b.contains('~'))
            })
    }

    /// Portée de la barre de recherche de la rubrique affichée (voir `sscope`).
    pub(super) fn bar_scope(&self) -> &'static str {
        match self.lstack.first().map(|p| p.b.as_str()) {
            Some("FEplaylist_aggregation") => "pl",
            Some(b) if b.starts_with("FEmy_youtube~") => "wl",
            // rubriques : recherche limitée seulement si le réglage le demande (sinon tout YouTube, sans quota)
            Some(b) if b.starts_with("FEtopics_") => match sbv_place(b) {
                "lib" | "chan" => "",
                _ if self.pref("topic_q") != "topic" => "",
                x => x,
            },
            _ => "",
        }
    }

    /// Jours suivants de l'historique quand on approche du bas.
    fn hist_more(&mut self) {
        let r = self.r;
        let ck = self.web_cookie.clone();
        let Some(p) = self.lstack.last_mut() else { return };
        // playlist : une vidéo par rangée, on anticipe davantage
        let ahead = if p.b.starts_with("VL") { 12 } else { 4 };
        if p.more.is_empty() || p.busy || r + ahead < p.rows.len() {
            return;
        }
        if p.b == "FEhistory" {
            let Some(ck) = ck else { return };
            p.busy = true;
            fetch_hist_more(&self.c, ck, p.more.clone());
        } else {
            p.busy = true;
            fetch_page_more(&self.c, &p.b, &p.more);
        }
    }

    /// Barre de l'historique : recherche limitée à l'historique (page de recherche, bouton ←).
    fn open_hist_search(&mut self) {
        self.search_back = Some((self.tab, self.r, self.cols.clone()));
        self.open_search();
        self.hsearch = true;
        self.sq.clear();
        self.sres.clear();
        self.ssug.clear();
        self.reset_focus();
    }

    /// Touches de la Bibliothèque : rangées, Retour remonte d'une page puis ouvre le menu.
    /// Sous-page de la Bibliothèque en grille (À regarder plus tard, Playlists, Vos vidéos…) : comme l'appli TV,
    /// sans menu de gauche, titre en haut, flèche retour à gauche.
    /// Écran vide (page sans vidéo) : grand disque doux avec l'icône de la page, titre et phrase d'explication,
    /// centrés autour de (cx, cy) pour remplir le vide (plutôt que l'écran nu de YouTube).
    pub(super) fn draw_empty(&self, gl: &mut Gl, cx: f32, cy: f32, icon: u32, title: &str, desc: &str) {
        let iy = cy - 120.0;
        gl.circle(cx, iy, 112.0, [1.0, 1.0, 1.0, 0.035]);
        gl.circle(cx, iy, 86.0, [1.0, 1.0, 1.0, 0.06]);
        gl.circle(cx, iy, 62.0, [1.0, 1.0, 1.0, 0.08]);
        gl.icon(icon, cx, iy, 72, false, [0.88, 0.88, 0.88, 1.0]);
        let tw = gl.measure(title, 40, 2);
        gl.text(title, cx - tw / 2.0, cy + 54.0, 40, 2, FOC, 1400.0);
        for (k, l) in wrap(gl, desc, 28, 0, 820.0, 3).iter().enumerate() {
            let w = gl.measure(l, 28, 0);
            gl.text(l, cx - w / 2.0, cy + 112.0 + 40.0 * k as f32, 28, 0, [0.67, 0.67, 0.67, 1.0], 900.0);
        }
    }

    pub(super) fn lib_sub(&self) -> bool {
        self.tab == 4 && self.chan_tab_ret.is_none() && self.lstack.len() > 1 && self.lstack.last().is_some_and(|p| !p.b.starts_with("VL"))
    }

    /// Sous-page en grille (pas l'Historique, qui garde son écran par jour avec ses boutons).
    /// Grille où la sélection se déplace et les cartes restent en place : sous-pages de la Bibliothèque, et les
    /// rubriques du menu À regarder plus tard et Playlists (mêmes pages, avec le menu de gauche).
    pub(super) fn grid_nav(&self) -> bool {
        self.lib_grid()
            || (self.tab == 4 && self.chan_tab_ret.is_some())
            || (self.tab == 4
                && self.chan_tab_ret.is_none()
                && self.lstack.len() == 1
                && self.lstack[0].b.starts_with("FEmy_youtube~cAc") | (self.lstack[0].b == "FEplaylist_aggregation"))
    }

    pub(super) fn lib_grid(&self) -> bool {
        self.lib_sub() && self.lstack.last().is_some_and(|p| p.b != "FEhistory")
    }

    pub(super) fn key_lib(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        // playlist vide : seul le bouton « Retour » (sélectionné) : OK revient en arrière
        if self.tab == 4 && self.lstack.last().is_some_and(|p| p.b.starts_with("VL") && !p.loading && p.rows.iter().all(|r| r.items.is_empty())) && ok {
            return self.key_lib(4);
        }
        // page de playlist : gauche → boutons (boucle, description), droite → la liste
        if self.tab == 4 && self.lstack.last().is_some_and(|p| p.b.starts_with("VL")) {
            let desc = self.lstack.last().is_some_and(|p| p.title.split('\u{1}').nth(2).is_some_and(|d| !d.is_empty()));
            if self.plbtn > 0 {
                match k {
                    22 if self.plbtn == 2 => self.plbtn = 1,
                    22 => self.plbtn = 0,
                    21 if self.plbtn == 1 && desc => self.plbtn = 2,
                    23 | 66 | 96 if self.plbtn == 1 => {
                        self.pl_loop = !self.pl_loop;
                    }
                    23 | 66 | 96 => {
                        if let Some(d) = self.lstack.last().and_then(|p| p.title.split('\u{1}').nth(2).map(str::to_owned)) {
                            self.toast(d);
                        }
                    }
                    4 | 111 => self.plbtn = 0,
                    _ => {}
                }
                return true;
            }
            if k == 21 {
                self.plbtn = 1;
                return true;
            }
        }
        // flèche retour d'une sous-page : OK revient en arrière, droite retourne à la grille
        if self.lback {
            if !self.lib_sub() {
                self.lback = false;
            } else {
                match k {
                    22 => self.lback = false,
                    23 | 66 | 96 | 4 | 111 => {
                        self.lback = false;
                        return self.key_lib(4);
                    }
                    _ => {}
                }
                return true;
            }
        }
        let hist = self.on_history();
        let topic = self.on_topic();
        // menu du filtre de l'historique ouvert : haut / bas, OK choisit (historique rechargé), Retour ferme
        if let Some(i) = self.hfdrop {
            match k {
                19 => self.hfdrop = Some(i.saturating_sub(1)),
                20 => self.hfdrop = Some((i + 1).min(HIST_FNAMES.len() - 1)),
                23 | 66 | 96 => {
                    self.hfdrop = None;
                    if HIST_F.swap(i, std::sync::atomic::Ordering::Relaxed) != i {
                        self.pcache.remove("FEhistory");
                        if let Some(p) = self.lstack.last_mut().filter(|p| p.b == "FEhistory") {
                            *p = LPage { b: "FEhistory".into(), loading: true, ..Default::default() };
                        }
                        fetch_page(&self.c, "FEhistory", self.web_cookie.clone());
                        self.reset_focus();
                        self.hbar = 3;
                    }
                }
                4 | 111 | 21 | 22 => self.hfdrop = None,
                _ => {}
            }
            return true;
        }
        // haut de l'historique (« Rechercher dans l'historique ») et des rubriques (« Rechercher ») : micro et barre ;
        // historique : puis les boutons à droite (3 filtre, 4 suspendre / activer, 5 tout effacer)
        if (hist || topic) && self.hbar > 0 {
            let last = if hist && self.web_cookie.is_some() { 5 } else { 2 };
            match k {
                20 | 4 | 111 => self.hbar = 0,
                21 if self.hbar >= 2 => self.hbar -= 1,
                // Historique ouvert depuis la Bibliothèque : à gauche du micro, la flèche retour
                21 if self.lib_sub() => {
                    self.hbar = 0;
                    self.lback = true;
                }
                22 if self.hbar < last => self.hbar += 1,
                22 => {}
                _ if ok && self.hbar == 3 => self.hfdrop = Some(HIST_F.load(std::sync::atomic::Ordering::Relaxed)),
                _ if ok && self.hbar == 4 => {
                    // confirmation avant de suspendre / réactiver (comme le site)
                    self.confirm = Some((if self.hpaused { "hist:resume" } else { "hist:pause" }.into(), String::new()));
                }
                _ if ok && self.hbar == 5 => {
                    self.confirm = Some(("hist:clear".into(), String::new()));
                }
                21 => {
                    self.hbar = 0;
                    self.rail = true;
                    self.ri = self.rail_here();
                }
                _ if ok => {
                    let mic = self.hbar == 1;
                    self.hbar = 0;
                    if hist {
                        self.open_hist_search();
                    } else {
                        // Retour (bouton ←) ramènera à la rubrique, comme depuis l'accueil ; recherche limitée à la
                        // rubrique (jeux vidéo, directs…) ou à la liste (À regarder plus tard, Playlists)
                        let sc = self.bar_scope();
                        self.search_back = Some((self.tab, self.r, self.cols.clone()));
                        self.open_search();
                        self.sscope = sc;
                        self.sq.clear();
                        self.sres.clear();
                        self.ssug.clear();
                    }
                    if mic {
                        self.start_voice();
                    }
                }
                _ => {}
            }
            return true;
        }
        if matches!(k, 4 | 111) && self.lstack.len() <= 1 && self.chan_tab_ret.is_some() {
            let (r, cols) = self.chan_tab_ret.take().unwrap_or_default();
            self.tab = 2;
            self.lstack.clear();
            self.r = r;
            self.cols = cols;
            self.ax.clear();
            self.ay.snap(r as f32);
            return true;
        }
        if matches!(k, 4 | 111) {
            if self.lstack.len() > 1 {
                self.lstack.pop();
                let (r, cols) = self.lstack.last().map(|p| (p.r, p.cols.clone())).unwrap_or_default();
                self.reset_focus();
                if cols.len() == self.rows().len() {
                    self.r = r;
                    self.cols = cols;
                    self.ax.clear();
                    self.ay.snap(r as f32);
                }
            } else {
                self.rail = true;
                self.ri = self.rail_here();
            }
            return true;
        }
        // onglet de chaîne : boutons de tri en haut à droite (Les plus récentes / Populaires / Les plus anciennes)
        let chips = self.lstack.last().map(|p| p.chips.clone()).unwrap_or_default();
        if let Some(i0) = self.lchip {
            // gauche / droite : le tri survolé est appliqué tout de suite (appli TV)
            let i = match k {
                21 => i0.saturating_sub(1),
                22 => (i0 + 1).min(chips.len().saturating_sub(1)),
                _ => i0,
            };
            if matches!(k, 21 | 22) {
                self.lchip = Some(i);
                if i == i0 || chips.get(i).is_some_and(|c| c.2) {
                    return true;
                }
            }
            // OK sur le tri déjà affiché : comme la flèche du bas (première vidéo), sans recharger
            if matches!(k, 23 | 66 | 96) && chips.get(i).is_some_and(|c| c.2) {
                self.lchip = None;
                return true;
            }
            match k {
                20 | 4 | 111 => self.lchip = None,
                21 | 22 | 23 | 66 | 96 => {
                    // page rechargée avec ce tri (même onglet, même libellé)
                    if let (Some(c), Some(p)) = (chips.get(i), self.lstack.last()) {
                        let mut f = p.b.splitn(3, '~');
                        let (id, label) = (f.next().unwrap_or("").to_owned(), f.nth(1).unwrap_or("").to_owned());
                        let b = format!("{id}~{}~{label}", enc(&c.1));
                        let mut np = LPage { b: b.clone(), loading: true, chips: chips.clone(), ..Default::default() };
                        for (j, x) in np.chips.iter_mut().enumerate() {
                            x.2 = j == i;
                        }
                        np.title = p.title.clone();
                        if let Some(last) = self.lstack.last_mut() {
                            *last = np;
                        }
                        fetch_page(&self.c, &b, self.web_cookie.clone());
                        self.reset_focus();
                    }
                    // survol : on reste sur les boutons ; OK : on descend dans la grille
                    self.lchip = if matches!(k, 21 | 22) { Some(i) } else { None };
                }
                _ => {}
            }
            return true;
        }
        let n = self.rows().len();
        if n == 0 {
            if (hist || topic) && k == 19 {
                self.hbar = 1;
            }
            // sous-page vide (Podcasts sans podcast enregistré…) : la flèche retour reste accessible
            if k == 21 && self.lib_sub() {
                self.lback = true;
            }
            if k == 19 && !chips.is_empty() {
                self.lchip = Some(chips.iter().position(|c| c.2).unwrap_or(0));
            }
            return true;
        }
        let c = self.cols.get(self.r).copied().unwrap_or(0);
        let len = self.rows().get(self.r).map_or(0, |r| r.items.len());
        match k {
            19 if self.r > 0 && self.grid_nav() => {
                self.r -= 1;
                let l = self.rows().get(self.r).map_or(1, |r| r.items.len());
                self.cols[self.r] = c.min(l.saturating_sub(1));
            }
            19 if self.r > 0 => self.r -= 1,
            19 if hist || topic => self.hbar = 1,
            19 if !chips.is_empty() => self.lchip = Some(chips.iter().position(|c| c.2).unwrap_or(0)),
            20 if self.r + 1 < n && self.grid_nav() => {
                self.r += 1;
                let l = self.rows().get(self.r).map_or(1, |r| r.items.len());
                self.cols[self.r] = c.min(l.saturating_sub(1));
            }
            20 if self.r + 1 < n => {
                self.r += 1;
                self.hist_more();
            }
            21 if c > 0 => self.cols[self.r] = c - 1,
            // page « Vidéos » / « Playlists » d'une chaîne : pas de menu de gauche (appli TV)
            21 if self.chan_tab_ret.is_some() => {}
            21 if self.lib_sub() => self.lback = true,
            21 => {
                self.rail = true;
                self.ri = self.rail_here();
            }
            22 if c + 1 < len => self.cols[self.r] = c + 1,
            22 if self.grid_nav() && self.r + 1 < n => {
                self.r += 1;
                self.cols[self.r] = 0;
            }
            _ if ok => {
                if let Some(id) = self.cur().map(|x| x.id.clone()) {
                    if id == "FErefresh" {
                        // rubrique rechargée (nouvelles vidéos), sélection en haut
                        if let Some(b) = self.lstack.first().map(|p| p.b.clone()) {
                            self.pcache.remove(&b);
                            self.open_topic(&b);
                        }
                    } else if id.starts_with("FE") || id.starts_with("VL") {
                        self.push_page(&id);
                    } else if id.len() == 24 && id.starts_with("UC") {
                        self.open_channel(&id);
                    } else if self.cur().is_some_and(|x| x.short || x.badges.starts_with("REEL")) {
                        self.open_reel_from_row();
                    } else if self.lstack.last().is_some_and(|p| p.b.starts_with("VL")) {
                        let ids: Vec<String> = self.rows().iter().flat_map(|r| r.items.iter()).map(|x| x.id.clone()).collect();
                        let pos = ids.iter().position(|x| *x == id).unwrap_or(0);
                        self.queue = ids;
                        self.qpos = pos;
                        self.play(id, None);
                    } else {
                        self.play(id, Some((self.r, c)));
                    }
                }
            }
            _ => {}
        }
        self.focus_at = Instant::now();
        true
    }

    /// Tuile colorée de la Bibliothèque (300×166, dégradé horizontal, titre gras en bas à gauche).
    fn draw_worm(&self, gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool) {
        let (w, h, r) = (300.0, 166.0, 13.0);
        let hex = |s: &str| -> Rgba {
            let v = u32::from_str_radix(s, 16).unwrap_or(0x444444);
            [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0]
        };
        let mut c = it.th.split(' ');
        // « 270deg » : la première couleur est à droite
        let right = hex(c.next().unwrap_or("444444"));
        let left = c.next().map(hex).unwrap_or(right);
        gl.rrect(x, y, w, h, r, left);
        gl.rrect(x + w - 2.0 * r, y, 2.0 * r, h, r, right);
        gl.hgrad(x + r, y, w - 2.0 * r, h, left, right);
        if foc {
            gl.ring(x - 8.5, y - 8.5, w + 17.0, h + 17.0, r + 8.5, 9.0, FOC);
        }
        let lines = wrap(gl, &it.title, 34, 2, w - 48.0, 2);
        let n = lines.len();
        for (i, l) in lines.iter().enumerate() {
            gl.text(l, x + 24.0, y + 135.0 - 48.0 * (n - 1 - i) as f32, 34, 2, WHITE, w - 40.0);
        }
    }

    /// Bibliothèque (appli TV) : tuiles colorées, puis Historique, À regarder plus tard, Playlists… en cartes
    /// de 528 px ; les pages ouvertes depuis ici (Historique, playlist) ont un titre et une grille de 3.
    /// Couleur du squelette (pulsation, apparaît après un court délai).
    pub(super) fn skel_col(&self) -> Rgba {
        let a = self.skel_alpha();
        let t = self.empty_since.map_or(0.0, |s| s.elapsed().as_secs_f32());
        let k = 0.5 + 0.5 * (t * std::f32::consts::TAU / 1.4).sin();
        let g = 0.13 + 0.045 * k;
        [g, g, g, a]
    }

    /// Squelette d'une grille (onglet de chaîne, sous-page de la Bibliothèque, À regarder plus tard, Playlists) :
    /// n cartes par rangée, sans titre de rangée ; Shorts : titre sur la miniature (rien dessous).
    #[allow(clippy::too_many_arguments)]
    fn draw_grid_skel(&self, gl: &mut Gl, x0: f32, y0: f32, n: usize, w: f32, h: f32, step: f32, pitch: f32, short: bool) {
        let c = self.skel_col();
        if c[3] <= 0.0 {
            return;
        }
        let mut y = y0;
        while y < 1080.0 {
            for j in 0..n {
                let x = x0 + step * j as f32;
                gl.rrect(x, y, w, h, 13.0, c);
                if !short {
                    gl.rrect(x, y + h + 26.0, w * 0.86, 30.0, 10.0, c);
                    gl.rrect(x, y + h + 72.0, w * 0.5, 24.0, 10.0, c);
                }
            }
            y += pitch;
        }
    }

    pub(super) fn draw_lib(&mut self, gl: &mut Gl, sx: f32) {
        self.draw_lib_page(gl, sx);
        // boutons de tri (onglet de chaîne) par-dessus le bandeau du titre, alignés à droite (fin à 1772, mesuré)
        let Some(page) = self.lstack.last() else { return };
        if page.chips.is_empty() {
            if page.loading && self.chan_tab_ret.is_some() && self.tab == 4 {
                let label = tab_label(&page.b);
                let ws: &[f32] = match label.as_str() {
                    l if l.contains("Vidéos") => &[307.0, 220.0, 316.0],
                    l if l.contains("Shorts") => &[307.0, 220.0, 316.0],
                    l if l.contains("Playlists") => &[262.0, 330.0],
                    _ => &[],
                };
                let c = self.skel_col();
                let mut x = if label.contains("Shorts") { 1827.0 } else { 1773.0 };
                for w in ws.iter().rev() {
                    x -= w;
                    gl.rrect(x, 84.0, *w, 72.0, 16.0, c);
                    x -= 23.0;
                }
            }
            return;
        }
        let chips = page.chips.clone();
        // bord droit des boutons = bord droit de la dernière carte de la rangée (appli TV, mesuré) : 3 vidéos
        // (117 + 2 × 564 + 528 = 1773) ou 5 Shorts (117 + 4 × 351 + 306 = 1827) ; 72 px de haut centrés sur le
        // titre (y 84 à 156), 23 px d'écart. Tri choisi : gris clair ; bouton sélectionné : blanc avec halo.
        let label = tab_label(&page.b);
        let shorts = page.rows.iter().flat_map(|r| r.items.iter()).next().map_or(label.contains("Shorts"), |x| x.short);
        let mut x = if shorts { 1827.0 } else { 1773.0 };
        let ws: Vec<f32> = chips.iter().map(|c| gl.measure(&c.0, 24, 0) + 72.0).collect();
        for (i, c) in chips.iter().enumerate().rev() {
            x -= ws[i];
            let foc = self.lchip == Some(i) && !self.rail;
            if foc {
                gl.halo(x, 84.0, ws[i], 72.0, 16.0);
            }
            let bg = if foc { FOC } else if c.2 { [0.34, 0.34, 0.34, 1.0] } else { [0.153, 0.153, 0.153, 1.0] };
            gl.rrect(x, 84.0, ws[i], 72.0, 16.0, bg);
            gl.text(&c.0, x + 36.0, 128.0, 24, 0, if foc { INK } else { FOC }, ws[i]);
            x -= 23.0;
        }
    }

    fn draw_lib_page(&mut self, gl: &mut Gl, sx: f32) {
        const BGC: Rgba = [0.059, 0.059, 0.059, 1.0];
        let Some(page) = self.lstack.last().cloned() else { return };
        if page.b.starts_with("VL") {
            return self.draw_playlist(gl, sx, &page);
        }
        // page d'une chaîne (Vidéos, Playlists) : sans menu de gauche, le contenu commence plus à gauche
        let sub = self.lib_grid();
        let grid = self.grid_nav();
        // onglet d'une chaîne (Vidéos, Shorts, Playlists…) : cartes à x 117, 1re rangée à y 192, titre 44 px
        let ctab = self.chan_tab_ret.is_some() && self.tab == 4;
        let x0 = if ctab { 117.0 } else if sub { 156.0 } else { 156.0 + sx };
        // titre en haut : pages ouvertes depuis la Bibliothèque, et la section Historique
        let topic = self.on_topic();
        // sous-page en grille : 1re rangée de cartes en haut (y 186), 534 px par rangée (appli TV, mesuré)
        let head = if ctab { 40.0 } else if sub { 34.0 } else if self.lstack.len() > 1 || page.b == "FEhistory" || page.b == "FEplaylist_aggregation" || page.b.contains('~') || topic { 100.0 } else { 0.0 };
        let rows = page.rows;
        // historique : la rangée des vidéos d'un jour (sans titre) suit de près celle de ses Shorts
        let hist = page.b == "FEhistory";
        // vidéos d'un jour (Historique) ou vidéos sous leur rangée de Shorts : rangée rapprochée
        let tight = |r: &Row| if (hist && r.title.is_empty()) || r.title.starts_with('\u{6}') { 110.0 } else { 0.0 };
        let pitch = |r: &Row| {
            if r.items.iter().all(|x| x.id.starts_with("FE")) {
                270.0
            } else if ctab && r.items.iter().all(|x| x.short) {
                // onglet Shorts : 5 par rangée, 645 px d'une rangée à l'autre
                645.0
            } else if ctab {
                534.0
            } else if r.items.iter().all(|x| x.short) {
                740.0 - tight(r) + sub_dy(r)
            } else if sub {
                534.0
            } else {
                638.0 - tight(r) + sub_dy(r)
            }
        };
        let ry = self.ay.v.max(0.0);
        let base = (ry.floor() as usize).min(rows.len().saturating_sub(1));
        let cum = |i: usize| rows[..i].iter().map(pitch).sum::<f32>();
        let scroll = if rows.is_empty() {
            0.0
        } else {
            // la rangée regardée reste au même endroit, titrée ou non
            let f = ry - base as f32;
            let tb = tight(&rows[base]) * (1.0 - f) + rows.get(base + 1).map_or(0.0, |r| tight(r)) * f;
            cum(base) + f * pitch(&rows[base]) - tb
        };
        // onglet Shorts (d'après les cartes, sinon son libellé pendant le chargement)
        let label = tab_label(&page.b);
        let shorts_tab = rows.iter().flat_map(|r| r.items.iter()).next().map_or(label.contains("Shorts"), |x| x.short);
        if rows.is_empty() {
            if page.loading && grid {
                // grille : 3 vidéos (ou 5 Shorts) par rangée, sans titre de rangée
                let (n, w, h, step, p) = if shorts_tab && ctab { (5, 306.0, 458.0, 351.0, 645.0) } else if ctab || sub { (3, 528.0, 297.0, 564.0, 534.0) } else { (3, 528.0, 297.0, 564.0, 638.0) };
                self.draw_grid_skel(gl, x0, 114.0 + head + 38.0, n, w, h, step, p, shorts_tab && ctab);
            } else if page.loading {
                self.draw_skeleton(gl, x0, 114.0 + head, 528.0 / 720.0, 2);
            } else {
                let (i, t, d) = empty_text(&page.b);
                self.draw_empty(gl, (x0 + 1920.0) / 2.0 - 40.0, 560.0, i, t, d);
            }
        }
        for (r, row) in rows.iter().enumerate() {
            let ty = 114.0 + head + cum(r) - scroll - tight(row);
            if ty > 1100.0 {
                break;
            }
            if ty < -800.0 {
                continue;
            }
            let foc_row = r == self.r && !self.rail && self.hbar == 0 && self.lchip.is_none() && !self.lback;
            if !row.title.is_empty() && !row.title.starts_with('\u{6}') {
                if let (Some(u), t) = row_icon(&row.title) {
                    let u = u.to_owned();
                    self.want_img_sized(&u, 88, 88);
                    self.avatar(gl, &u, t, x0, ty - 38.0, 54.0);
                }
                if hist {
                    // historique : le jour seul, sans logo Shorts devant les rangées de Shorts
                    gl.text(&row.title, x0, ty, 30, 1, if foc_row { FOC } else { [0.87, 0.87, 0.87, 1.0] }, 1500.0);
                } else {
                    Self::row_title(gl, row, x0, ty, foc_row);
                }
            }
            // rangée avec sous-titre : cartes 21 px plus bas
            let ty = ty + sub_dy(row);
            let cf = self.ax.get(r).map_or(0.0, |x| x.v);
            let c = self.cols.get(r).copied().unwrap_or(0);
            // carrés (297 px) et artistes ronds : 333 px d'une carte à l'autre (appli TV) ; positions cumulées (une
            // rangée peut mêler carrés et cartes 16:9 : « Écoutes récentes »)
            let step_of = |it: &Item| {
                if it.id.starts_with("FE") {
                    336.0
                } else if it.badges == "GAME" {
                    249.0
                } else if it.badges.split(',').any(|b| b == "SQUARE") || (it.id.len() == 24 && it.id.starts_with("UC")) {
                    333.0
                } else if it.short && ctab {
                    // onglet Shorts d'une chaîne : 351 px (5 par rangée)
                    351.0
                } else if it.short {
                    342.0
                } else {
                    564.0
                }
            };
            // grille d'une sous-page (et À regarder plus tard / Playlists) : les cartes restent en place, la
            // sélection se déplace
            let off = if grid {
                0.0
            } else {
                let k = (cf.max(0.0).floor() as usize).min(row.items.len().saturating_sub(1));
                row.items[..k].iter().map(step_of).sum::<f32>() + (cf - k as f32) * row.items.get(k).map_or(0.0, step_of)
            };
            let mut px = x0 - off;
            for (j, it) in row.items.iter().enumerate() {
                let sq = it.badges.split(',').any(|b| b == "SQUARE");
                let x = px;
                px += step_of(it);
                if x < -700.0 {
                    continue;
                }
                if x > 1920.0 {
                    break;
                }
                let foc = foc_row && j == c;
                if it.id == "FErefresh" {
                    // « Actualiser » (appli TV, mesuré) : 504×450 à la place du titre de rangée, flèche circulaire
                    let (y, w, h) = (ty - 28.0, 504.0, 450.0);
                    gl.rrect(x, y, w, h, 24.0, [0.133, 0.133, 0.133, 1.0]);
                    if foc {
                        gl.ring(x - 8.5, y - 8.5, w + 17.0, h + 17.0, 32.5, 9.0, FOC);
                    }
                    let l = "Actualiser";
                    let lw = gl.measure(l, 44, 0);
                    gl.text(l, x + (w - lw) / 2.0, y + 86.0, 44, 0, FOC, w);
                    gl.icon(ic::REPLAY, x + w / 2.0, y + 236.0, 310, false, FOC);
                } else if it.id.starts_with("FE") && it.title.is_empty() && !row.title.is_empty() {
                    // fin d'une rangée de la Bibliothèque (Historique, À regarder plus tard…) : « Plus » (appli TV,
                    // mesuré) : disque gris de la hauteur des miniatures, trois points, « Plus » dessous
                    let (cy, r) = (ty + 38.0 + 148.5, 148.5);
                    let cx = x + r;
                    gl.circle(cx, cy, r, [0.13, 0.13, 0.13, 1.0]);
                    if foc {
                        gl.ring(cx - r - 8.5, cy - r - 8.5, 2.0 * r + 17.0, 2.0 * r + 17.0, r + 8.5, 9.0, FOC);
                    }
                    for k in 0..3 {
                        gl.circle(cx + 30.0 * (k as f32 - 1.0), cy, 10.0, FOC);
                    }
                    let l = "Plus";
                    let lw = gl.measure(l, 34, 2);
                    gl.text(l, cx - lw / 2.0, cy + r + 62.0, 34, 2, FOC, 300.0);
                } else if it.id.starts_with("FE") {
                    self.draw_worm(gl, it, x, ty - 24.0, foc);
                } else if it.badges == "GAME" {
                    self.draw_game_tile(gl, it, x, ty + 38.0, foc);
                } else if sq {
                    self.draw_square_tile(gl, it, x, ty + 38.0, foc);
                } else if it.id.len() == 24 && it.id.starts_with("UC") {
                    self.draw_chan_tile(gl, it, x, ty + 38.0, foc);
                } else if it.short {
                    self.draw_short(gl, it, x, ty + 38.0, foc);
                } else {
                    self.draw_card(gl, it, x, ty + 38.0, foc, 528.0 / 720.0);
                }
            }
        }
        if head > 0.0 && (page.b == "FEhistory" || topic) {
            // micro + « Rechercher dans l'historique » (même barre que l'accueil)
            const SB: Rgba = [0.153, 0.153, 0.153, 1.0];
            gl.rect(0.0, 0.0, gl.w, 166.0, BGC);
            let hb = if self.rail { 0 } else { self.hbar };
            // historique : boutons à droite, placés pour le menu replié (menu ouvert : tout glisse, ils sont coupés
            // au bord de l'écran) ; la barre s'arrête avant
            let btns = !topic && self.web_cookie.is_some();
            let bw = if btns { (self.hist_btn_x(gl) - 24.0 - 246.0).min(630.0) } else if topic { 630f32.max(gl.measure(scope_label(self.bar_scope()), 36, 2) + 90.0) } else { 630.0 };
            // fonds, sélection qui glisse (micro, barre, boutons, vidéo sélectionnée), puis contenus
            let (mr, br) = ([156.0 + sx, 66.0, 72.0, 72.0], [246.0 + sx, 66.0, bw, 72.0]);
            gl.circle(192.0 + sx, 102.0, 36.0, SB);
            gl.rrect(br[0], br[1], br[2], br[3], 36.0, SB);
            let hr = if btns { self.hist_btn_rects(gl, sx) } else { vec![] };
            for q in &hr {
                gl.rrect(q[0], q[1], q[2], q[3], 36.0, SB);
            }
            let btn = match hb as usize {
                1 => Some((mr, 36.0)),
                2 => Some((br, 36.0)),
                i @ 3..=5 => hr.get(i - 3).map(|q| (*q, 36.0)),
                _ => None,
            };
            let hl = if self.rail { None } else { self.top_glide(gl, 2, btn) };
            gl.icon(ic::MIC, 192.0 + sx, 101.0, 42, false, super::mix(FOC, BLACK, cover_k(hl, mr)));
            let base = if hb == 1 { FOC } else { TXT };
            gl.text(if hb == 1 { "Recherche vocale" } else if topic { scope_label(self.bar_scope()) } else { "Rechercher dans l'historique" }, 278.0 + sx, 114.0, 36, 2, super::mix(base, BLACK, cover_k(hl, br)), bw - 50.0);
            if btns {
                self.draw_hist_buttons(gl, sx, hl);
            }
            // Historique ouvert depuis la Bibliothèque : sous-page, flèche retour à gauche (pas de menu)
            if self.lib_sub() {
                if self.lback {
                    gl.circle(78.0, 540.0, 36.0, FOC);
                    gl.icon(ic::ARROW_BACK, 78.0, 540.0, 36, false, BLACK);
                } else {
                    gl.circle(78.0, 540.0, 36.0, [0.153, 0.153, 0.153, 1.0]);
                    gl.icon(ic::ARROW_BACK, 78.0, 540.0, 36, false, FOC);
                }
            }
        } else if head > 0.0 {
            gl.rect(0.0, 0.0, gl.w, if sub { 150.0 } else { 166.0 }, BGC);
            let t = if page.title.is_empty() && page.b == "FEhistory" { "Historique".to_owned() } else if page.title.is_empty() { self.lstack.iter().rev().nth(1).and_then(|p| p.rows.iter().flat_map(|r| r.items.iter()).find(|i| i.id == page.b).map(|i| i.title.clone())).unwrap_or_default() } else { page.title.clone() };
            if t.is_empty() && page.loading {
                let c = self.skel_col();
                if ctab {
                    gl.rrect(117.0, 100.0, 340.0, 44.0, 10.0, c);
                } else if sub {
                    gl.rrect(156.0, 84.0, 300.0, 36.0, 10.0, c);
                } else {
                    gl.rrect(x0 + 18.0, 82.0, 340.0, 44.0, 10.0, c);
                }
            }
            if sub {
                // titre 36 px à gauche des cartes ; flèche retour au milieu à gauche (sélectionnable)
                gl.text(&t, 156.0, 114.0, 36, 2, FOC, 1400.0);
                if self.lback {
                    gl.circle(78.0, 540.0, 36.0, FOC);
                    gl.icon(ic::ARROW_BACK, 78.0, 540.0, 36, false, BLACK);
                } else {
                    gl.circle(78.0, 540.0, 36.0, [0.153, 0.153, 0.153, 1.0]);
                    gl.icon(ic::ARROW_BACK, 78.0, 540.0, 36, false, FOC);
                }
            } else {
                if ctab {
                    gl.text(&t, 117.0, 136.0, 44, 2, FOC, 900.0);
                } else {
                    gl.text(&t, x0 + 18.0, 119.0, 45, 2, FOC, 1400.0);
                }
            }
        }
    }

    /// Boutons de l'historique (appli TV, mesuré : 72 px de haut, 24 px d'écart, icône puis texte) : filtre,
    /// « Suspendre l'historique » / « Activer l'historique », « Tout effacer ». Collés à droite, le dernier aligné
    /// sur le bord droit des cartes (1812), ou à gauche de l'horloge si elle est affichée.
    /// Boutons de l'historique : libellés et largeurs, bord gauche du premier.
    fn hist_btn_layout(&self, gl: &mut Gl) -> ([&'static str; 3], [f32; 3], f32) {
        let f = HIST_F.load(std::sync::atomic::Ordering::Relaxed);
        let labels = [HIST_FNAMES[f.min(4)], if self.hpaused { "Activer l'historique" } else { "Suspendre l'historique" }, "Tout effacer"];
        let ws = labels.map(|l| 73.0 + gl.measure(l, 28, 1) + 36.0);
        let mut right: f32 = 1812.0;
        if matches!(self.pref("clock"), "1" | "2" | "3") {
            let (h, m) = local_hm();
            let cw = gl.measure(&format!("{h:02}:{m:02}"), 44, 1);
            right = right.min(1860.0 - cw - 32.0);
        }
        (labels, ws, right - ws.iter().sum::<f32>() - 24.0 * 2.0)
    }

    fn hist_btn_x(&self, gl: &mut Gl) -> f32 {
        self.hist_btn_layout(gl).2
    }

    /// Boutons de l'historique : rectangles (fond dessiné par la page, sous la sélection qui glisse).
    fn hist_btn_rects(&self, gl: &mut Gl, sx: f32) -> Vec<[f32; 4]> {
        let (_, ws, x0) = self.hist_btn_layout(gl);
        let mut x = x0 + sx;
        ws.iter().map(|w| {
            let q = [x, 66.0, *w, 72.0];
            x += w + 24.0;
            q
        }).collect()
    }

    fn draw_hist_buttons(&mut self, gl: &mut Gl, sx: f32, hl: Option<[f32; 4]>) {
        let f = HIST_F.load(std::sync::atomic::Ordering::Relaxed);
        let (labels, ws, x0) = self.hist_btn_layout(gl);
        let mut x = x0 + sx;
        let mut fx = x;
        for (i, l) in labels.iter().enumerate() {
            let c = super::mix(FOC, BLACK, cover_k(hl, [x, 66.0, ws[i], 72.0]));
            let (ix, iy) = (x + 42.0, 102.0);
            match i {
                0 => {
                    // filtre : trois traits de plus en plus courts
                    fx = x;
                    for (k, w) in [26.0, 18.0, 10.0].iter().enumerate() {
                        gl.rrect(ix - 13.0, iy - 10.0 + 9.0 * k as f32, *w, 3.0, 1.5, c);
                    }
                }
                1 => gl.icon(if self.hpaused { ic::PLAY_ARROW } else { ic::HISTORY }, ix, iy, 34, false, c),
                _ => {
                    // corbeille
                    gl.rrect(ix - 12.0, iy - 11.0, 24.0, 3.0, 1.5, c);
                    gl.rrect(ix - 4.0, iy - 15.0, 8.0, 4.0, 1.5, c);
                    gl.ring(ix - 9.0, iy - 7.0, 18.0, 21.0, 3.0, 2.5, c);
                    gl.rect(ix - 3.5, iy - 3.0, 2.0, 12.0, c);
                    gl.rect(ix + 1.5, iy - 3.0, 2.0, 12.0, c);
                }
            }
            gl.text(l, x + 73.0, 112.0, 28, 1, c, ws[i]);
            x += ws[i] + 24.0;
        }
        // horloge affichée et page décalée par le menu ouvert : les boutons s'arrêtent avant l'horloge
        // (fondu vers le fond sur 48 px, puis plus rien jusqu'au bord de l'écran)
        // opaque même pendant l'apparition de la page (fondu, glissement) : rien ne transparaît dessous ; le fondu
        // grandit avec le décalage (rien quand le menu est fermé : les boutons s'arrêtent déjà avant l'horloge)
        if sx > 0.5 && matches!(self.pref("clock"), "1" | "2" | "3") {
            let (h, m) = local_hm();
            let lim = 1860.0 - gl.measure(&format!("{h:02}:{m:02}"), 44, 1) - 32.0;
            let bg = super::BG;
            let (a, ox) = (gl.alpha, gl.ox);
            gl.alpha = 1.0;
            gl.ox = 0.0;
            let fw = sx.min(48.0);
            gl.hgrad(lim - fw, 56.0, fw, 92.0, [bg[0], bg[1], bg[2], 0.0], bg);
            gl.rect(lim, 56.0, gl.w - lim, 92.0, bg);
            gl.alpha = a;
            gl.ox = ox;
        }
        // menu du filtre : sous le bouton, coche sur le filtre actuel
        if let Some(sel) = self.hfdrop {
            let (w, ih) = (360.0, 72.0);
            let y = 154.0;
            gl.rrect(fx, y, w, ih * HIST_FNAMES.len() as f32 + 16.0, 18.0, [0.13, 0.13, 0.13, 0.98]);
            // sélection posée à l'ouverture, puis glisse d'un choix à l'autre
            let hl = self.blk(gl, &self.gpop, &self.gpopr, 4, None, Some(([fx + 8.0, y + 8.0 + ih * sel as f32, w - 16.0, ih], 12.0, 1.0)));
            for (k, name) in HIST_FNAMES.iter().enumerate() {
                let iy = y + 8.0 + ih * k as f32;
                let c = ink(hl, FOC, [fx + 8.0, iy, w - 16.0, ih]);
                gl.text(name, fx + 32.0, iy + ih / 2.0 + 10.0, 28, 1, c, w - 100.0);
                if k == f {
                    gl.icon(ic::CHECK, fx + w - 44.0, iy + ih / 2.0, 34, false, c);
                }
            }
        }
    }

    /// Capacités de l'aperçu : basse définition (carte de 720 px), sans HDR, démarrage rapide.
    fn preview_caps(&self) -> String {
        let c = match self.pref("codec") {
            "vp9" => "vp9,avc1",
            "avc1" => "avc1",
            _ => "av01,vp9,avc1",
        };
        format!("c={c}&h=480&fps=30&hdr=0&ac=opus,mp4a")
    }

    fn stop_preview(&mut self) {
        if let Some(p) = self.pv.take() {
            if p.started {
                crate::play_stop_bg();
                crate::jv::vr(0, 0, 1920, 1080, 0);
                crate::jv::keep_on(false);
            }
        }
    }

    /// Aperçu vidéo de la carte sélectionnée : démarre après 1,5 s d'immobilité, s'arrête dès que la sélection
    /// bouge. true = à redessiner.
    /// Direct regardé en accéléré pour rattraper le retard : vitesse normale une fois le direct rejoint.
    pub(super) fn tick_live_speed(&mut self) -> bool {
        if self.speed > 1.0 && self.playing.as_ref().is_some_and(|p| p.live) && self.live_lag().1 {
            self.speed = 1.0;
            crate::set_speed(1.0);
            self.toast("Direct rejoint : vitesse normale");
            return true;
        }
        false
    }

    /// Rubrique Musique (YouTube Music) affichée : réglages d'aperçu « Uniquement sur YouTube Music ».
    pub(super) fn in_music(&self) -> bool {
        self.tab == 4 && self.lstack.first().is_some_and(|p| p.b == "FEtopics_music")
    }

    /// Réglage à trois choix : « 1 » partout, « music » seulement dans la rubrique Musique, « 0 » nulle part.
    fn pref_where(&self, k: &str) -> bool {
        match self.pref(k) {
            "1" => true,
            "music" => self.in_music(),
            _ => false,
        }
    }

    /// Opacité de la miniature au-dessus de l'aperçu : 1 jusqu'à ce que la première image soit sûrement affichée
    /// (120 ms après « prête »), puis fondu de 280 ms vers la vidéo (comme l'appli TV : pas d'écran noir).
    pub(super) fn pv_fade(&self) -> f32 {
        // la miniature reste entière tant que la vidéo n'avance pas à l'écran (première image décodée ≠ affichée :
        // sinon on voyait du noir), puis fondu enchaîné de 300 ms vers la vidéo
        let ms = self.pv.as_ref().and_then(|p| p.fade_at).map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0);
        if self.pv.as_ref().is_some_and(|p| p.fade_at.is_none()) {
            return 1.0;
        }
        1.0 - (ms / 600.0).clamp(0.0, 1.0)
    }

    pub(super) fn tick_preview(&mut self, animating: bool) -> bool {
        let ok = self.pref_where("preview")
            && self.playing.is_none()
            && !self.rail
            && !self.reel
            && self.menu.is_none()
            && self.picker.is_none()
            && self.wait_gen.is_none()
            && self.replay.is_none()
            && self.pending_play.is_none()
            && matches!(self.tab, 0 | 1 | 2 | 3 | 4);
        let fc = self.foc_card.borrow().clone();
        // toute carte de vidéo : 16:9, carrée, Short, playlist et mix (leur première vidéo), directs compris
        let target = fc.filter(|_| ok).filter(|f| self.cur().is_some_and(|c| c.id == f.0 && (c.id.len() == 11 || c.id.starts_with("VL"))) && !self.hidden.contains_key(&f.0));
        if let Some(p) = &self.pv {
            let same = target.as_ref().is_some_and(|t| t.0 == p.id && (t.1 - p.rect.0).abs() < 2.0 && (t.2 - p.rect.1).abs() < 2.0 && (t.3 - p.rect.2).abs() < 2.0);
            if !same {
                self.stop_preview();
                return true;
            }
            if p.started && !p.shown && crate::video_ready() {
                let p = self.pv.as_mut().unwrap();
                p.shown = true;
                p.shown_at = Some(Instant::now());
                p.pos0 = crate::play_pos_ms();
                return true;
            }
            // fondu quand la lecture a avancé de 250 ms depuis la première image (images vraiment affichées), ou
            // au plus tard 1,5 s après
            if p.shown && p.fade_at.is_none() {
                let adv = match (p.pos0, crate::play_pos_ms()) {
                    (Some(a), Some(b)) => b - a >= 450,
                    (None, Some(b)) => b >= 450,
                    _ => false,
                };
                if adv || p.shown_at.is_some_and(|t| t.elapsed() > Duration::from_millis(2000)) {
                    self.pv.as_mut().unwrap().fade_at = Some(Instant::now());
                }
                return true;
            }
            // barre de progression de l'aperçu : redessin deux fois par seconde (barres d'un carré : en continu)
            let sq = self.cur().is_some_and(|c| c.badges.split(',').any(|b| b == "SQUARE"));
            let fading = p.fade_at.is_some_and(|t| t.elapsed() < Duration::from_millis(700));
            if p.shown && p.drawn.is_none_or(|t| t.elapsed() >= Duration::from_millis(if fading { 16 } else if sq { 33 } else { 500 })) {
                self.pv.as_mut().unwrap().drawn = Some(Instant::now());
                return true;
            }
            if !p.started {
                if let Some(r) = p.res.clone() {
                    let (x, y, w, h) = p.rect;
                    crate::l!("aperçu {} ({}x{})", p.id, r.w, r.h);
                    // la vidéo couvre la carte en gardant ses proportions (carré : le centre de l'image, comme l'appli
                    // TV) ; Short dans une carte 16:9 : entier au centre. Seule la carte est découpée : le reste du
                    // plan vidéo reste caché sous l'interface.
                    let reel = self.cur().is_some_and(|c| c.badges.starts_with("REEL"));
                    let (vw0, vh0) = (r.w.max(1) as f32, r.h.max(1) as f32);
                    let k = if reel { (w / vw0).min(h / vh0) } else { (w / vw0).max(h / vh0) };
                    let (vw, vh) = (vw0 * k, vh0 * k);
                    crate::jv::vr((x + (w - vw) / 2.0).round() as i32, (y + (h - vh) / 2.0).round() as i32, vw.round() as i32, vh.round() as i32, 0);
                    // son de l'aperçu (réglage, partout ou seulement dans Musique) : volume normalisé
                    let a = self.pref_where("pv_sound").then(|| r.a.clone());
                    if a.is_some() {
                        crate::set_mute(false);
                        crate::set_gain(10f32.powf((-r.loud).min(0.0) / 20.0));
                    }
                    crate::play_preview(r.v, a);
                    self.pv.as_mut().unwrap().started = true;
                }
            }
            return false;
        }
        let Some((id, x, y, w, h)) = target else { return false };
        let delay = self.pref("pv_delay").parse::<u64>().unwrap_or(1500).clamp(300, 10_000);
        if animating || self.focus_at.elapsed() < Duration::from_millis(delay) {
            return false;
        }
        self.pv = Some(Prev { id: id.clone(), rect: (x, y, w, h), res: None, started: false, shown: false, shown_at: None, drawn: None, pos0: None, fade_at: None });
        let (srv, dev, caps) = (self.c.srv.clone(), self.c.dev.clone(), self.preview_caps());
        // playlist / mix : sa première vidéo (couverture = première vidéo, sinon la page de la playlist)
        let th = self.cur().map(|c| c.th.clone()).unwrap_or_default();
        let c = self.c.clone();
        thread::spawn(move || {
            let vid = if !id.starts_with("VL") {
                Some(id.clone())
            } else if let Some(v) = mix_seed(&th) {
                // mix : la vidéo de son image
                Some(v)
            } else if th.len() == 11 {
                Some(th)
            } else {
                q(&c, &format!("/v1/browse?b={id}")).ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("h\t")).and_then(|l| l.split('\t').next()).filter(|v| v.len() == 11).map(str::to_owned))
            };
            let Some(vid) = vid else { return };
            if let Ok(r) = net::resolve(&srv, &vid, &dev, &caps) {
                send(Ev::PrevRes(id, r));
            }
        });
        false
    }

    /// Commande reçue d'un téléphone (cast).
    pub(super) fn on_cast(&mut self, l: &str) {
        let f: Vec<&str> = l.split('\t').collect();

        let arg = |i: usize| f.get(i).copied().unwrap_or("");
        match arg(0) {
            // volume réglé sur le téléphone : volume de la TV
            "vol" => {
                if let Ok(v) = arg(1).trim().parse::<f64>() {
                    crate::jv::volume(v.round() as i32);
                }
            }
            // sous-titres choisis sur le téléphone : langue (vide = désactivés)
            "cc" => {
                let lang = arg(1).trim().to_owned();
                let asr = arg(2) == "1";
                if lang.is_empty() {
                    self.cc_sel = None;
                    self.cues.clear();
                } else if let Some((i, ..)) = self
                    .cc_tracks
                    .iter()
                    .find(|t| t.1 == lang && t.3 == asr)
                    .or_else(|| self.cc_tracks.iter().find(|t| t.1 == lang))
                    .or_else(|| self.cc_tracks.iter().find(|t| t.1.split('-').next() == lang.split('-').next()))
                    .cloned()
                {
                    self.cc_sel = Some(i);
                    self.cues.clear();
                    let id = self.cc_for.clone().unwrap_or_default();
                    fetch_cc(&self.c, &id, i);
                } else {
                    self.toast("Sous-titres demandés par le téléphone : indisponibles pour cette vidéo");
                }
            }
            "p" => {
                let id = arg(1).to_owned();
                if id.len() != 11 {
                    return;
                }
                let t = (arg(2).parse::<f64>().unwrap_or(0.0) * 1000.0) as i64;
                let mut ids: Vec<String> = arg(4).split(',').filter(|s| s.len() == 11).map(str::to_owned).collect();
                if ids.is_empty() {
                    ids.push(id.clone());
                }
                self.qpos = ids.iter().position(|x| *x == id).unwrap_or(0);
                self.queue = ids;
                self.cast_active = true;
                self.picker = None;
                self.menu = None;
                self.pv = None;
                if self.playing.is_some() && self.playing_id.as_deref() == Some(id.as_str()) {
                    self.ended = false;
                    self.upnext = None;
                    crate::play_seek(t);
                    self.show_ov();
                    return;
                }
                if self.reel {
                    self.exit_reel();
                }
                self.cast_at = Some((id.clone(), t));
                self.play_next(id);
            }
            "q" => {
                let ids: Vec<String> = arg(1).split(',').filter(|s| s.len() == 11).map(str::to_owned).collect();
                if !ids.is_empty() {
                    if let Some(cur) = self.playing_id.clone() {
                        self.qpos = ids.iter().position(|x| *x == cur).unwrap_or(self.qpos);
                    }
                    self.queue = ids;
                }
            }
            // vidéo terminée relancée par le téléphone (sa lecture en boucle) : depuis le début
            "play" if self.playing.is_some() && self.ended => {
                self.ended = false;
                self.upnext = None;
                crate::play_seek(0);
                if self.paused {
                    self.paused = crate::play_pause();
                }
            }
            "play" if self.playing.is_some() && self.paused => self.paused = crate::play_pause(),
            "pause" if self.playing.is_some() && !self.paused => {
                self.paused = crate::play_pause();
                self.show_ov();
            }
            "seek" if self.playing.is_some() => {
                let t = (arg(1).parse::<f64>().unwrap_or(0.0) * 1000.0) as i64;
                // Home Assistant (« keep ») : une vidéo en pause y reste, l'image se cale sur la nouvelle position ;
                // téléphone : la lecture reprend, comme avec la télécommande
                if self.paused && arg(2) == "keep" {
                    self.seek_hold = Some(Instant::now());
                } else if self.paused {
                    self.paused = false;
                }
                if self.ended {
                    self.ended = false;
                    self.upnext = None;
                }
                if self.playing.as_ref().is_some_and(|p| p.live) {
                    crate::play_live_seek(Some(t), self.playing.as_ref().map_or(5000, |p| p.seg));
                } else {
                    crate::play_seek(t);
                }
                self.show_ov();
            }
            "next" | "prev" => {
                let next = arg(0) == "next";
                let at_q = self.playing_id.as_deref() == self.queue.get(self.qpos).map(|s| s.as_str());
                let n = self.qpos as isize + if next { 1 } else { -1 };
                if let Some(id) = (at_q && n >= 0).then(|| self.queue.get(n as usize).cloned()).flatten() {
                    self.qpos = n as usize;
                    self.play_next(id);
                } else if self.playing.is_some() {
                    // hors file (Home Assistant) : comme les boutons ⏮ ⏭ du lecteur
                    if next {
                        match self.sugg_auto.clone().or_else(|| self.sugg.first().map(|x| x.id.clone())) {
                            Some(id) => self.play_next(id),
                            None => self.adjacent(1),
                        }
                    } else {
                        match self.phist.pop() {
                            Some(id) => self.play(id, None),
                            None => self.adjacent(-1),
                        }
                    }
                }
            }
            // ajout à la file (Home Assistant) : « qa id next » (jouée ensuite) ou « qa id add » (à la fin)
            "qa" if arg(1).len() == 11 => {
                let id = arg(1).to_owned();
                let at_q = self.playing_id.as_deref() == self.queue.get(self.qpos).map(|s| s.as_str());
                if !at_q {
                    self.queue = self.playing_id.clone().into_iter().collect();
                    self.qpos = 0;
                }
                if self.playing.is_none() {
                    self.queue = vec![id.clone()];
                    self.qpos = 0;
                    self.play_next(id);
                } else if arg(2) == "next" {
                    self.queue.insert((self.qpos + 1).min(self.queue.len()), id);
                } else {
                    self.queue.push(id);
                }
                self.toast("Ajoutée à la file d'attente");
            }
            "stop" if self.playing.is_some() => self.stop_playing(),
            // qualité choisie sur le téléphone : relue à la même position avec la nouvelle limite
            // piste audio choisie sur le téléphone (vidéo doublée) : relue à la même position
            "atrack" if self.playing.is_some() => {
                let cur = self.cur_track();
                if let (Some(t), Some(id)) = (self.cur_tracks().into_iter().find(|t| t.0 == arg(1) && t.0 != cur), self.playing_id.clone()) {
                    self.a_force = Some((id.clone(), t.0));
                    let pos = crate::play_pos_ms().unwrap_or(0);
                    self.res.remove(&id);
                    self.cast_at = Some((id.clone(), pos.max(1001)));
                    let at = self.playing.as_ref().and_then(|p| p.at);
                    self.play(id, at);
                    self.toast(format!("Piste audio : {}", t.1));
                }
            }
            // « Annuler » du compte à rebours sur le téléphone : comme la croix de l'écran de fin
            "dismiss" => {
                if self.upnext.take().is_some() {
                    self.up_skip = self.playing_id.clone();
                    self.es_nav = false;
                    self.es_foc = 0;
                }
            }
            // vitesse choisie sur le téléphone
            "speed" if self.playing.is_some() => {
                if let Ok(sp) = arg(1).parse::<f32>() {
                    self.speed = sp.clamp(0.25, 4.0);
                    crate::set_speed(self.speed);

                }
            }
            // lecture en boucle choisie sur le téléphone
            "loop" => {
                self.looping = if arg(1) == "1" { self.playing_id.clone() } else { None };
                self.toast(if self.looping.is_some() { "Lecture en boucle activée" } else { "Lecture en boucle désactivée" });
            }
            // télécommande du téléphone : comme les touches de la télécommande de la TV
            "key" => {
                let k = match arg(1) {
                    "UP" => 19,
                    "DOWN" => 20,
                    "LEFT" => 21,
                    "RIGHT" => 22,
                    "ENTER" => 23,
                    _ => 4,
                };
                self.key(k);
            }
            // recherche vocale du téléphone : résultats sur la TV
            "vq" if !arg(1).trim().is_empty() => {
                let t = arg(1).trim().to_owned();
                self.on_voice(10, t, 0.0);
            }
            "vlisten" => {}
            "conn" => {
                self.cast_active = true;
                self.toast(format!("{} est connecté à la TV", if arg(1).is_empty() { "Un appareil" } else { arg(1) }));
            }
            "disc" => self.toast(format!("{} s'est déconnecté", if arg(1).is_empty() { "Un appareil" } else { arg(1) })),
            _ => {}
        }
    }

    /// Historique YouTube : déclaration au début de la vidéo, à chaque pause/reprise, et le temps regardé à la
    /// cadence de l'appli web (10, 20, 30 s, puis toutes les 40 s).
    pub(super) fn hist_tick(&mut self) {
        if self.web_cookie.is_none() || self.pref("hist") != "1" || self.reel {
            return;
        }
        let Some(id) = self.playing_id.clone().filter(|_| self.playing.as_ref().is_some_and(|p| !p.live && p.dur > 0)) else { return };
        if !crate::video_ready() || crate::play_pos_ms().is_none() {
            return;
        }
        let new = self.hist_id.as_deref() != Some(id.as_str());
        if new {
            self.hist_n = 0;
            self.hist_seg = None;
        }
        let every = Duration::from_secs(if self.hist_n <= 3 { 10 } else { 40 });
        if new || self.paused != self.hist_paused || (!self.paused && self.hist_at.elapsed() >= every) {
            self.hist_id = Some(id);
            self.hist_send(self.paused);
        }
    }

    pub(super) fn hist_send(&mut self, paused: bool) {
        let (Some(id), Some(c)) = (self.hist_id.clone(), self.web_cookie.clone()) else { return };
        let t = crate::play_pos_ms().unwrap_or(0) as f64 / 1000.0;
        let d = self.playing.as_ref().map_or(0, |p| p.dur) as f64 / 1000.0;
        self.hist_at = Instant::now();
        self.hist_paused = paused;
        self.hist_n += 1;
        let seg = self.hist_seg.take().map(|s| format!("&s={s:.1}")).unwrap_or_default();
        let seg = if std::mem::take(&mut self.hist_final) { seg + "&f=1" } else { seg };
        let (srv, dev) = (self.c.srv.clone(), self.c.dev.clone());
        thread::spawn(move || {
            let p = format!("/v1/history/ping?dev={dev}&id={id}&t={t:.1}&d={d:.1}&p={}{seg}", paused as u8);
            match net::http_post(&srv, &p, &c) {
                Ok(_) => {}
                Err(e) => {
                    crate::l!("historique : {e}");
                    if e.contains("non connectée") || e.contains("expir") {
                        send(Ev::WebExpired(e));
                    }
                }
            }
        });
    }

    /// Home Assistant : lecture, pause, arrêt envoyés au serveur à chaque changement (il prévient Home Assistant
    /// s'il est configuré : lumières tamisées pendant la lecture…).
    pub(super) fn ha_tick(&mut self) {
        let (id, st) = match (&self.playing_id, &self.playing) {
            (Some(id), Some(_)) if !self.reel => (id.clone(), if self.paused { 2 } else if crate::video_ready() { 1 } else { 3 }),
            _ => (String::new(), -1),
        };
        if st == 3 || self.ha_sig == (id.clone(), st) {
            return;
        }
        self.ha_sig = (id.clone(), st);
        let c = self.c.clone();
        thread::spawn(move || {
            let _ = q(&c, &format!("/v1/ha/state?v={id}&st={st}"));
        });
    }

    /// État de la lecture renvoyé aux téléphones : à chaque changement, et toutes les 5 s pendant la lecture.
    pub(super) fn cast_tick(&mut self) {
        // saut en pause demandé par Home Assistant : pause remise dès la première image à la nouvelle position
        if let Some(at) = self.seek_hold {
            let e = at.elapsed();
            if self.playing.is_none() {
                self.seek_hold = None;
            } else if (e >= Duration::from_millis(250) && crate::video_ready()) || e >= Duration::from_secs(3) {
                self.seek_hold = None;
                if !crate::play_pause() {
                    crate::play_pause();
                }
                self.paused = true;
            }
        }
        // envoyé même sans téléphone : Home Assistant suit l'état des TV
        if !crate::cast::enabled() {
            return;
        }
        let (id, st) = match (&self.playing_id, &self.playing) {
            // 0 : terminée (le téléphone peut la relancer : sa lecture en boucle)
            (Some(id), Some(_)) => (id.clone(), if self.paused { 2 } else if crate::video_ready() { 1 } else { 3 }),
            _ => (String::new(), -1),
        };
        // compte à rebours de l'enchaînement (vidéo suivante, secondes restantes) : annoncé aussitôt au téléphone
        let up = self.upnext.as_ref().filter(|u| !u.2).map(|u| (u.0.id.clone(), u.1.saturating_duration_since(Instant::now()).as_secs() as u32));
        let up_id = up.as_ref().map(|u| u.0.clone()).unwrap_or_default();
        let same = self.cast_sig == (id.clone(), st) && self.cast_up == up_id;
        // pause, rien : état renvoyé toutes les 5 s aussi (volume ou sous-titres changés sur la TV)
        if same && self.cast_sent.elapsed() < Duration::from_secs(5) {
            return;
        }
        let t = crate::play_pos_ms().unwrap_or(0) as f64 / 1000.0;
        let d = self.playing.as_ref().map_or(0, |p| p.dur) as f64 / 1000.0;
        // sous-titres : langue (« |a » : automatiques) ; qualité forcée (0 : auto), qualités, boucle
        let cc = self.cc_sel.and_then(|s| self.cc_tracks.iter().find(|x| x.0 == s)).map(|x| format!("{}{}", x.1, if x.3 { "|a" } else { "" })).unwrap_or_default();
        let q = self.q_force.as_ref().filter(|q| self.playing_id.as_deref() == Some(q.0.as_str())).map_or(0, |q| q.1);
        let lp = self.looping.is_some() && self.looping == self.playing_id;
        // pistes audio (vidéo doublée) : jouée et liste « id~nom~1|… »
        let tracks = self.cur_tracks();
        let at = if tracks.len() > 1 { self.cur_track() } else { String::new() };
        let ats = tracks.iter().map(|t| format!("{}~{}~{}", t.0, t.1.replace(['~', '|'], " "), t.2 as u8)).collect::<Vec<_>>().join("|");
        crate::cast::state(&id, t, d, st, self.qpos, &cc, q, lp, &at, &ats, up.as_ref().map(|u| (u.0.as_str(), u.1)));
        self.cast_up = up_id;
        self.cast_sig = (id, st);
        self.cast_sent = Instant::now();
    }

    /// Couleur de la partie lue de la barre de lecture (`foc` : barre sélectionnée).
    pub(super) fn bar_color(&self, foc: bool) -> Rgba {
        self.bar_paint(foc).first()
    }

    /// Sections du menu dans l'ordre choisi : (indice de RAIL, affichée).
    /// Rubriques affichées dans le menu (Bibliothèque, Jeux vidéo, Historique…) : pages demandées en arrière-plan et
    /// gardées en cache, pour s'afficher aussitôt au survol (une seule fois, 3 s après la première grille).
    pub(super) fn prefetch_sections(&mut self) {
        // sections du menu affichées seulement (invité : sans celles qui demandent un compte, refusées par YouTube)
        let ids: Vec<usize> = self.rail_order();
        for id in ids {
            let Some(b) = super::sec_browse(id) else { continue };
            if self.pcache.contains_key(b) || self.lstack.iter().any(|p| p.b == b) {
                continue;
            }
            self.prefetch.insert(b.to_owned());
            // la Bibliothèque est demandée sans cookie (comme à son ouverture)
            fetch_page(&self.c, b, if b == "FElibrary" { None } else { self.web_cookie.clone() });
        }
    }

    pub(super) fn sections(&self) -> Vec<(usize, bool)> {
        let mut v: Vec<(usize, bool)> = vec![];
        for s in self.pref("sections").split(',') {
            let (hid, k) = match s.trim().strip_prefix('!') {
                Some(k) => (true, k),
                None => (false, s.trim()),
            };
            if let Some(i) = super::SEC_KEYS.iter().position(|x| *x == k) {
                if !v.iter().any(|x| x.0 == i) {
                    v.push((i, !hid));
                }
            }
        }
        for i in 0..super::SEC_KEYS.len() {
            if !v.iter().any(|x| x.0 == i) {
                v.push((i, true));
            }
        }
        v
    }

    fn save_sections(&mut self, v: &[(usize, bool)]) {
        let s = v.iter().map(|(i, on)| format!("{}{}", if *on { "" } else { "!" }, super::SEC_KEYS[*i])).collect::<Vec<_>>().join(",");
        self.set_pref("sections", &s);
    }

    /// Entrées affichées du menu de gauche (indices de RAIL), Paramètres en dernier.
    pub(super) fn rail_order(&self) -> Vec<usize> {
        let guest = self.guest();
        let mut o: Vec<usize> = self.sections().into_iter().filter(|x| x.1 && !(guest && super::account_only(x.0))).map(|x| x.0).collect();
        o.push(super::R_UPD);
        o.push(super::R_SET);
        o
    }

    fn start_sec(&self) -> usize {
        super::SEC_KEYS.iter().position(|x| *x == self.pref("start")).unwrap_or(1)
    }

    /// Section ouverte au démarrage (Accueil : rien à faire).
    pub(super) fn open_start(&mut self) {
        let s = self.start_sec();
        if s != super::R_HOME {
            crate::l!("section au démarrage : {}", super::SEC_KEYS[s]);
            self.open_section(s);
        }
    }

    /// Page Sections : haut/bas choisit (ou déplace la section saisie), droite/gauche passe du nom à l'œil
    /// puis à la maison ; OK saisit/pose la section, l'affiche/la masque, ou en fait la section de départ.
    fn key_sections(&mut self, k: i32) -> bool {
        let mut v = self.sections();
        let n = v.len();
        let (mut r, mut c, mut g) = self.sec;
        r = r.min(n - 1);
        match k {
            19 | 20 => {
                let to = if k == 19 { r.checked_sub(1) } else { (r + 1 < n).then_some(r + 1) };
                if let Some(to) = to {
                    if g {
                        v.swap(r, to);
                        self.save_sections(&v);
                    }
                    r = to;
                }
            }
            21 if c > 0 => c -= 1,
            21 if !g => self.set_in = false,
            22 if !g => c = (c + 1).min(2),
            4 | 111 if g => g = false,
            4 | 111 => self.set_in = false,
            23 | 66 | 96 => match c {
                0 => g = !g,
                1 => {
                    if v[r].1 && super::SEC_KEYS[v[r].0] == self.pref("start") {
                        self.toast("La section ouverte au démarrage reste affichée");
                    } else {
                        v[r].1 = !v[r].1;
                        self.save_sections(&v);
                    }
                }
                _ => {
                    if !v[r].1 {
                        v[r].1 = true;
                        self.save_sections(&v);
                    }
                    self.set_pref("start", super::SEC_KEYS[v[r].0]);
                }
            },
            _ => {}
        }
        self.sec = (r, c, g);
        true
    }

    /// Page Sections (colonne de droite des Paramètres).
    fn draw_sections(&self, gl: &mut Gl, cx: f32) {
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        const OFF: Rgba = [0.5, 0.5, 0.5, 1.0];
        let t = "Sections du menu";
        let tw = gl.measure(t, 40, 2);
        gl.text(t, cx - tw / 2.0, 252.0, 40, 2, FOC, 1200.0);
        let h = "Ordre du menu, sections affichées et section ouverte au démarrage";
        let hw = gl.measure(h, 22, 0);
        gl.text(h, cx - hw / 2.0, 292.0, 22, 0, TXT, 1200.0);
        let start = self.start_sec();
        // la liste dépasse l'écran (16 sections) : elle défile pour garder l'entrée choisie visible, avec une marge
        // en bas comme les autres réglages ; flèches haut / bas (et « +N ») quand des entrées sont cachées
        let secs = self.sections();
        let vis = ((1020.0 - 322.0 + 8.0) / 64.0) as usize;
        let first = if secs.len() > vis && self.set_in { (self.sec.0 + 1).saturating_sub(vis) } else { 0 };
        let chev = |gl: &mut Gl, x: f32, y: f32, up: bool| {
            let d = if up { -9.0 } else { 9.0 };
            gl.line((x - 14.0, y - d / 2.0), (x, y + d), 4.0, TXT);
            gl.line((x, y + d), (x + 14.0, y - d / 2.0), 4.0, TXT);
        };
        if first > 0 {
            chev(gl, cx + 444.0, 322.0 + 28.0, true);
        }
        if first + vis < secs.len() {
            let yl = 322.0 + 64.0 * (vis - 1) as f32 + 28.0;
            chev(gl, cx + 444.0, yl, false);
            let more = format!("+{}", secs.len() - first - vis);
            gl.text(&more, cx + 426.0, yl + 50.0, 22, 1, TXT, 80.0);
        }
        // fonds, sélection qui glisse (nom, œil, maison), puis contenus
        let rows: Vec<(usize, usize, bool)> = secs.into_iter().enumerate().skip(first).take(vis).map(|(i, (id, on))| (i, id, on)).collect();
        let mut to = None;
        for &(i, _, _) in &rows {
            let y = 322.0 + 64.0 * (i - first) as f32;
            gl.rrect(cx - 400.0, y, 640.0, 56.0, 28.0, OPT);
            gl.circle(cx + 292.0, y + 28.0, 28.0, OPT);
            gl.circle(cx + 372.0, y + 28.0, 28.0, OPT);
            if self.sec.0 == i {
                to = Some(match self.sec.1 {
                    0 => ([cx - 400.0, y, 640.0, 56.0], 28.0, 1.0),
                    k => ([cx + 264.0 + 80.0 * (k - 1) as f32, y, 56.0, 56.0], 28.0, 1.0),
                });
            }
        }
        let hl = self.blk_set(gl, 1, to);
        for (i, id, on) in rows {
            let y = 322.0 + 64.0 * (i - first) as f32;
            let (label, icon) = super::RAIL[id];
            let grab = self.set_in && self.sec.0 == i && self.sec.2;
            let col = ink(hl, if on { FOC } else { OFF }, [cx - 400.0, y, 640.0, 56.0]);
            gl.icon(icon, cx - 358.0, y + 28.0, 32, false, col);
            gl.text(label, cx - 322.0, y + 37.0, 26, 1, col, 470.0);
            if grab {
                gl.icon(ic::SWAP_VERT, cx + 200.0, y + 28.0, 34, false, col);
            }
            for (k, (ix, x)) in [(if on { ic::VISIBILITY } else { ic::VISIBILITY_OFF }, cx + 292.0), (ic::HOME, cx + 372.0)].into_iter().enumerate() {
                let st = k == 1 && id == start;
                let c = ink(hl, if (k == 1 && !st) || !on { OFF } else { FOC }, [x - 28.0, y, 56.0, 56.0]);
                gl.icon(ix, x, y + 28.0, 30, st, c);
            }
        }
    }

    /// Page SponsorBlock : haut/bas choisit la catégorie, gauche/droite passe de la pastille à l'œil puis à l'action.
    /// OK sur la pastille : choix de la couleur ; sur l'œil : affichée ou non sur la barre ; sur l'action : menu des
    /// 4 actions.
    fn key_sponsor(&mut self, k: i32) -> bool {
        if self.look.pick.is_some() {
            return self.key_look(0, k);
        }
        let (mut r, mut c, mut pop, mut ps) = self.sbp;
        let n = SB_CATS.len();
        r = r.min(n - 1);
        let cat = SB_CATS[r].0;
        let poi = cat == "poi_highlight";
        let (vis, act, col) = self.sb_cfg(cat);
        match pop {
            // menu des actions
            1 => match k {
                19 => ps = ps.saturating_sub(1),
                20 => ps = (ps + 1).min(SB_ACTS.len() - 1),
                4 | 111 | 21 => pop = 0,
                23 | 66 | 96 => {
                    self.sb_set(cat, vis, ps as u8, col);
                    pop = 0;
                }
                _ => {}
            },
            // couleurs (6 × 2)
            2 => match k {
                21 if ps % 7 > 0 => ps -= 1,
                22 if ps % 7 < 6 => ps += 1,
                19 if ps >= 7 => ps -= 7,
                20 if ps < 7 => ps += 7,
                4 | 111 => pop = 0,
                23 | 66 | 96 => {
                    self.sb_set(cat, vis, act, SB_PALETTE[ps]);
                    pop = 0;
                }
                _ => {}
            },
            _ => match k {
                19 => r = r.saturating_sub(1),
                20 => r = (r + 1).min(n - 1),
                21 if c > 0 => c -= 1,
                21 | 4 | 111 => self.set_in = false,
                22 => c = (c + 1).min(if poi { 1 } else { 2 }),
                23 | 66 | 96 => match c {
                    0 => {
                        // sélecteur de couleur (couleurs prêtes de SponsorBlock incluses, palette libre, code)
                        let _ = SB_PALETTE;
                        self.pick_sb(SB_CATS[r].0, col);
                    }
                    1 => self.sb_set(cat, !vis, act, col),
                    _ => {
                        pop = 1;
                        ps = act as usize;
                    }
                },
                _ => {}
            },
        }
        if SB_CATS[r].0 == "poi_highlight" {
            c = c.min(1);
        }
        self.sbp = (r, c, pop, ps);
        true
    }

    /// Page SponsorBlock (colonne de droite des Paramètres), sur le modèle de la page Sections : pastille de couleur
    /// et nom, œil (passage affiché sur la barre de lecture), puis l'action en menu déroulant.
    fn draw_sponsor(&self, gl: &mut Gl, cx: f32) {
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        const OFF: Rgba = [0.5, 0.5, 0.5, 1.0];
        const POP: Rgba = [0.16, 0.16, 0.16, 1.0];
        let t = "Passages";
        let tw = gl.measure(t, 40, 2);
        gl.text(t, cx - tw / 2.0, 252.0, 40, 2, FOC, 1200.0);
        let (r, c, pop, ps) = self.sbp;
        let _ = pop;
        let h = "Passages signalés par la communauté : affichage sur la barre et action pour chaque catégorie";
        let hw = gl.measure(h, 22, 0);
        gl.text(h, cx - hw / 2.0, 292.0, 22, 0, TXT, 1200.0);
        let (rx, rw) = (cx - 560.0, 560.0);
        let (ex, px, pw) = (cx + 44.0, cx + 90.0, 384.0);
        // fonds, sélection qui glisse (pastille, œil, action), puis contenus
        let mut to = None;
        for (i, (cat, _, _)) in SB_CATS.iter().enumerate() {
            let y = 322.0 + 64.0 * i as f32;
            gl.rrect(rx, y, rw, 56.0, 28.0, OPT);
            gl.circle(ex, y + 28.0, 28.0, OPT);
            let poi = *cat == "poi_highlight";
            if !poi {
                gl.rrect(px, y, pw, 56.0, 28.0, OPT);
            }
            if r == i {
                to = match c {
                    0 => Some(([rx, y, rw, 56.0], 28.0, 1.0)),
                    1 => Some(([ex - 28.0, y, 56.0, 56.0], 28.0, 1.0)),
                    _ if !poi => Some(([px, y, pw, 56.0], 28.0, 1.0)),
                    _ => None,
                };
            }
        }
        let hl = self.blk_set(gl, 2, if self.look.pick.is_some() { None } else { to });
        for (i, (cat, label, _)) in SB_CATS.iter().enumerate() {
            let y = 322.0 + 64.0 * i as f32;
            let (vis, act, col) = self.sb_cfg(cat);
            let k0 = ink(hl, OPT, [rx, y, rw, 56.0]);
            if k0 != OPT {
                gl.circle(rx + 42.0, y + 28.0, 15.0, super::mix(OPT, BLACK, cover_k(hl.map(|h| h.0), [rx, y, rw, 56.0])));
            }
            gl.circle(rx + 42.0, y + 28.0, 12.0, col);
            gl.text(label, rx + 76.0, y + 37.0, 26, 1, ink(hl, if vis || act > 0 { FOC } else { OFF }, [rx, y, rw, 56.0]), rw - 110.0);
            // œil
            gl.icon(if vis { ic::VISIBILITY } else { ic::VISIBILITY_OFF }, ex, y + 28.0, 30, false, ink(hl, if vis { FOC } else { OFF }, [ex - 28.0, y, 56.0, 56.0]));
            // action
            if *cat == "poi_highlight" {
                // croix directionnelle (haut en blanc), comme « Liens dans la vidéo » en fin de vidéo
                match self.dpad {
                    Some(t) if t != 0 => {
                        gl.image_rgba(t, px + 10.0, y + 8.0, 40.0, 40.0, 1.0);
                        gl.text("pour y accéder", px + 60.0, y + 37.0, 24, 1, FOC, pw - 60.0);
                    }
                    _ => {
                        gl.text("Haut pour y accéder", px + 26.0, y + 37.0, 24, 1, FOC, pw);
                    }
                }
                continue;
            }
            let tc = ink(hl, if act > 0 { FOC } else { OFF }, [px, y, pw, 56.0]);
            gl.text(SB_ACTS[act as usize], px + 26.0, y + 37.0, 24, 1, tc, pw - 80.0);
            gl.icon(ic::EXPAND_MORE, px + pw - 34.0, y + 28.0, 30, false, tc);
        }
        if self.look.pick.is_some() {
            return self.draw_look(gl, cx, 0);
        }
        if !self.set_in || pop == 0 {
            return;
        }
        let y = 322.0 + 64.0 * r as f32;
        if pop == 1 {
            // menu déroulant sous l'action (au-dessus pour les dernières rangées)
            let mh = 16.0 + 60.0 * SB_ACTS.len() as f32;
            let my = if y + 62.0 + mh > 1060.0 { y - 6.0 - mh } else { y + 62.0 };
            gl.rrect(px - 4.0, my, pw + 8.0, mh, 24.0, POP);
            let cur = self.sb_cfg(SB_CATS[r].0).1 as usize;
            // sélection posée sur le choix actuel à l'ouverture, puis glisse d'un choix à l'autre
            let hl = self.blk(gl, &self.gpop, &self.gpopr, 1, None, Some(([px + 4.0, my + 8.0 + 60.0 * ps as f32, pw - 8.0, 56.0], 28.0, 1.0)));
            for (k, a) in SB_ACTS.iter().enumerate() {
                let iy = my + 8.0 + 60.0 * k as f32;
                let tc = ink(hl, FOC, [px + 4.0, iy, pw - 8.0, 56.0]);
                gl.text(a, px + 26.0, iy + 37.0, 24, 1, tc, pw - 80.0);
                if k == cur {
                    gl.icon(ic::CHECK, px + pw - 34.0, iy + 28.0, 28, false, tc);
                }
            }
        } else {
            // couleurs sous la pastille
            let (bw, bh) = (7.0 * 64.0 + 24.0, 2.0 * 64.0 + 24.0);
            let by = if y + 62.0 + bh > 1060.0 { y - 6.0 - bh } else { y + 62.0 };
            gl.rrect(rx, by, bw, bh, 24.0, POP);
            // anneau qui glisse d'une couleur à l'autre
            let at = |k: usize| (rx + 12.0 + 32.0 + 64.0 * (k % 7) as f32, by + 12.0 + 32.0 + 64.0 * (k / 7) as f32);
            let (fx, fy) = at(ps);
            let g = self.gpop.get(2, [fx - 29.0, fy - 29.0, 58.0, 58.0]);
            gl.ring(g[0], g[1], g[2], g[3], g[3] / 2.0, 4.0, FOC);
            for (k, col) in SB_PALETTE.iter().enumerate() {
                let (sx, sy) = at(k);
                gl.circle(sx, sy, 21.0, *col);
            }
        }
    }

    /// Catégorie SponsorBlock de la vidéo en cours si elle est entièrement sponsorisée / en accès exclusif.
    pub(super) fn sb_now(&self) -> Option<String> {
        let id = self.playing_id.as_ref()?;
        let a = self.sb_full.clone().filter(|_| self.skips_for.as_ref() == Some(id));
        a.or_else(|| self.sbf.get(id).cloned().flatten()).filter(|c| self.sbv_label(c))
    }

    /// Couleur d'une catégorie « vidéo entière » : celle choisie dans Paramètres › SponsorBlock (accès exclusif :
    /// vert foncé de SponsorBlock).
    pub(super) fn sb_full_color(&self, cat: &str) -> Rgba {
        match cat {
            "exclusive_access" => [0.0, 0.54, 0.36, 1.0],
            c => self.sb_cfg(c).2,
        }
    }

    /// Pastille SponsorBlock (vidéo entièrement sponsorisée / autopromotion / accès exclusif) : fond de la couleur
    /// de la catégorie, logo (passer) et nom court, à l'échelle `sc`. Renvoie sa largeur.
    pub(super) fn draw_sb_pill(&self, gl: &mut Gl, cat: &str, x: f32, y: f32, sc: f32) -> f32 {
        let col = self.sb_full_color(cat);
        // texte noir sur les couleurs claires, blanc sur les foncées
        let lum = 0.299 * col[0] + 0.587 * col[1] + 0.114 * col[2];
        let ink = if lum > 0.55 { BLACK } else { WHITE };
        let label = match cat {
            "exclusive_access" => "Exclusif",
            "selfpromo" => "Autopromo",
            _ => "Sponsor",
        };
        let h = 40.0 * sc;
        let px = (22.0 * sc) as u16;
        let w = 46.0 * sc + gl.measure(label, px, 1) + 16.0 * sc;
        gl.rrect(x - 1.5, y - 1.5, w + 3.0, h + 3.0, h / 2.0 + 1.5, [0.0, 0.0, 0.0, 0.45 * gl.alpha]);
        gl.rrect(x, y, w, h, h / 2.0, col);
        gl.icon(ic::SKIP_NEXT, x + 24.0 * sc, y + h / 2.0, (26.0 * sc) as u16, false, ink);
        gl.text(label, x + 42.0 * sc, y + h / 2.0 + px as f32 * 0.36, px, 1, ink, w);
        w
    }

    /// Bouton « Chat en direct » : affiche ou masque le chat (demandé au premier affichage).
    pub(super) fn toggle_chat(&mut self) {
        let Some(id) = self.playing_id.clone() else { return };
        self.chat_show = !self.chat_show;
        if self.chat_show && self.chat_for.as_deref() != Some(id.as_str()) {
            self.chat.clear();
            self.chat_for = Some(id.clone());
            chat_start(&self.c, &id);
        }

    }

    /// Chat du direct (commandes masquées), comme l'appli TV : à droite, une carte sombre par message (avatar rond,
    /// nom, texte), les plus récents en bas ; Super Chat : en-tête de sa couleur (avatar, nom, montant) puis le
    /// message en plus grand.
    pub(super) fn draw_chat(&self, gl: &mut Gl) {
        if self.chat.is_empty() || self.chat_for != self.playing_id || !self.chat_show {
            return;
        }
        let (w, px) = match self.pref("chat_w") {
            "s" => (300.0, 21u16),
            "l" => (440.0, 27u16),
            _ => (360.0, 24u16),
        };
        let bg = match self.pref("chat_bg") {
            "dark" => 0.86,
            "none" => 0.0,
            _ => 0.62,
        };
        // horloge permanente sur la vidéo : le chat commence sous elle
        let top = if matches!(self.pref("clock"), "3" | "4") { 172.0 } else { 24.0 };
        let (x, bot) = (1920.0 - w - 150.0, 1040.0);
        let sh = bg < 0.3;
        let s = px as f32 / 24.0;
        let (av, pad) = (46.0 * s, 16.0 * s);
        let (tx, tw) = (x + pad + av + 14.0 * s, w - pad * 2.0 - av - 14.0 * s);
        let lh = px as f32 * 1.3;
        let txt = |gl: &mut Gl, t: &str, x: f32, y: f32, p: u16, wt: u8, c: Rgba, w: f32| {
            if sh {
                Self::text_sh(gl, t, x, y, p, wt, c, w);
            } else {
                gl.text(t, x, y, p, wt, c, w);
            }
        };
        let avatar = |gl: &mut Gl, m: &ChatMsg, cx: f32, cy: f32| match self.avatars.get(&m.photo) {
            Some(&t) => gl.rimage(t, cx - av / 2.0, cy - av / 2.0, av, av, av / 2.0, 1.0),
            None => {
                gl.circle(cx, cy, av / 2.0, [0.35, 0.35, 0.35, 1.0]);
                let l: String = m.a.trim_start_matches('@').chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                let lw = gl.measure(&l, (av * 0.5) as u16, 1);
                gl.text(&l, cx - lw / 2.0, cy + av * 0.18, (av * 0.5) as u16, 1, WHITE, av);
            }
        };
        let mut y = bot;
        for m in self.chat.iter().rev() {
            if m.paid.is_empty() {
                let lines = if m.t.is_empty() { vec![] } else { wrap(gl, &m.t, px, 0, tw, 5) };
                let h = (pad + (px as f32 * 1.1) + lh * lines.len() as f32 + pad * 0.6).max(av + pad * 2.0);
                if y - h < top {
                    break;
                }
                y -= h;
                if bg > 0.0 {
                    gl.rrect(x, y, w, h, 12.0, [0.06, 0.06, 0.06, bg]);
                }
                avatar(gl, m, x + pad + av / 2.0, y + pad + av / 2.0);
                let mut ly = y + pad + px as f32 * 0.85;
                txt(gl, &m.a, tx, ly, px - 2, 1, [0.82, 0.82, 0.82, 1.0], tw);
                for l in &lines {
                    ly += lh;
                    txt(gl, l, tx, ly, px, 0, WHITE, tw);
                }
                y -= 4.0;
            } else {
                // Super Chat : en-tête coloré (avatar, nom, montant), message en grand dessous
                let big = (px as f32 * 1.25) as u16;
                let lines = if m.t.is_empty() { vec![] } else { wrap(gl, &m.t, big, 0, w - pad * 2.0, 4) };
                let hh = av + pad * 2.0;
                let bh = if lines.is_empty() { 0.0 } else { pad * 1.4 + big as f32 * 1.25 * lines.len() as f32 };
                if y - hh - bh < top {
                    break;
                }
                y -= hh + bh;
                let ink = |c: Rgba| if 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2] > 0.6 { BLACK } else { WHITE };
                gl.rrect(x, y, w, hh + bh, 12.0, [m.bc[0], m.bc[1], m.bc[2], 0.92]);
                gl.rrect(x, y, w, hh, 12.0, m.hc);
                if bh > 0.0 {
                    gl.rect(x, y + hh - 12.0, w, 12.0, m.hc);
                }
                avatar(gl, m, x + pad + av / 2.0, y + hh / 2.0);
                let hi = ink(m.hc);
                gl.text(&m.a, tx, y + hh / 2.0 - 4.0, px - 2, 1, hi, tw);
                gl.text(&m.paid, tx, y + hh / 2.0 + px as f32 * 1.05, (px as f32 * 1.2) as u16, 2, hi, tw);
                let bi = ink(m.bc);
                let mut ly = y + hh + pad * 0.7 + big as f32;
                for l in &lines {
                    gl.text(l, x + pad, ly, big, 0, bi, w - pad * 2.0);
                    ly += big as f32 * 1.25;
                }
                y -= 4.0;
            }
        }
    }

    /// Rangée « Continuer à regarder » d'Android TV : la vidéo quittée en cours de route y entre (en tête), celle
    /// finie (ou à peine commencée) en sort ; 10 vidéos au plus, par profil (watchnext.txt).
    pub(super) fn watch_next(&mut self) {
        let Some(id) = self.playing_id.clone() else { return };
        let Some(p) = self.playing.as_ref().filter(|p| !p.live && p.dur > 0 && !self.reel) else { return };
        let (title, dur) = (p.title.replace(['\t', '\n'], " "), p.dur);
        let f = format!("{}/watchnext.txt", self.c.files);
        let mut v: Vec<String> = std::fs::read_to_string(&f).unwrap_or_default().lines().filter(|l| !l.starts_with(&format!("{id}\t"))).map(str::to_owned).collect();
        if let Some(&t) = self.pos.get(&id) {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
            v.insert(0, format!("{id}\t{title}\t{t}\t{dur}\t{now}"));
        }
        v.truncate(10);
        let s = v.join("\n");
        let _ = std::fs::write(&f, &s);
        crate::jv::watch_next(&s);
        self.launch_continue(&s);
    }

    /// Accueil : à 8 cartes du bout de la rangée regardée, sa suite est demandée (défilement sans fin).
    pub(super) fn page_row_more_tick(&mut self) {
        if self.tab != 4 || self.rail || self.playing.is_some() {
            return;
        }
        let (r, c) = (self.r, self.cols.get(self.r).copied().unwrap_or(0));
        let Some(p) = self.lstack.last_mut() else { return };
        let Some(row) = p.rows.get(r) else { return };
        // rangée coupée en Shorts / vidéos : la suite est celle de la rangée d'origine
        let t = row.title.trim_start_matches('\u{6}').to_owned();
        if c + 8 < row.items.len() || p.rbusy.contains(&t) {
            return;
        }
        let Some(tok) = p.rmore.get(&t).cloned() else { return };
        let b = p.b.clone();
        p.rbusy.insert(t.clone());
        fetch_page_row_more(&self.c, &b, &t, &tok);
    }

    pub(super) fn home_more_tick(&mut self) {
        if self.tab != 0 || self.rail || self.playing.is_some() {
            return;
        }
        let Some(row) = self.home.get(self.r) else { return };
        let c = self.cols.get(self.r).copied().unwrap_or(0);
        if c + 8 < row.items.len() || self.hmore_busy.contains(&row.title) {
            return;
        }
        let Some(tok) = self.hmore.get(&row.title).cloned() else { return };
        let t = row.title.clone();
        self.hmore_busy.insert(t.clone());
        fetch_row_more(&self.c, &t, &tok);
    }

    /// Chaîne « Continuer à regarder » de l'écran d'accueil (lanceur) : les vidéos commencées sur cette TV.
    pub(super) fn launch_continue(&self, wn: &str) {
        if self.pref("launcher") == "0" {
            return;
        }
        let mut o = "#continue\tContinuer à regarder\n".to_owned();
        for l in wn.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 4 {
                o.push_str(&format!("{}\t{}\t{}\t{}\n", f[0], f[1], f[3], f[2]));
            }
        }
        crate::jv::channels(&o);
    }

    /// Liste noire (réglage « f_block ») : (chaîne ?, nom ou mot-clé), dans l'ordre d'ajout.
    pub(super) fn blocks(&self) -> Vec<(bool, String)> {
        self.pref("f_block")
            .split('|')
            .filter_map(|e| match e.split_at(e.len().min(2)) {
                ("c:", n) if !n.is_empty() => Some((true, n.to_owned())),
                ("w:", n) if !n.is_empty() => Some((false, n.to_owned())),
                _ => None,
            })
            .collect()
    }

    fn save_blocks(&mut self, v: &[(bool, String)]) {
        let s = v.iter().map(|(c, n)| format!("{}{}", if *c { "c:" } else { "w:" }, n.replace(['|', '\n', '\r', '='], " "))).collect::<Vec<_>>().join("|");
        self.set_pref("f_block", &s);
    }

    /// Ajout à la liste noire (chaîne depuis le menu d'une carte, mot-clé saisi au clavier).
    pub(super) fn block_add(&mut self, chan: bool, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let mut v = self.blocks();
        if !v.iter().any(|b| b.0 == chan && fold(&b.1) == fold(name)) {
            v.push((chan, name.to_owned()));
            self.save_blocks(&v);
        }
        self.toast(if chan { format!("Chaîne « {name} » bloquée") } else { format!("Mot-clé « {name} » bloqué") });
    }

    /// Liste noire : ligne 0 « Ajouter un mot-clé » (clavier TV), puis les éléments (OK : retirer).
    fn key_block(&mut self, k: i32) -> bool {
        let v = self.blocks();
        let n = v.len() + 1;
        let (mut r, _) = self.blk.clone();
        r = r.min(n - 1);
        match k {
            19 => r = r.saturating_sub(1),
            20 => r = (r + 1).min(n - 1),
            4 | 111 | 21 => self.set_in = false,
            23 | 66 | 96 if r == 0 => {
                self.blk.1 = Some(String::new());
                self.ime_open = true;
                self.ime_sel = None;
                crate::jv::ime_mode(3, "");
            }
            23 | 66 | 96 => {
                let mut v = v;
                let (c, name) = v.remove(r - 1);
                self.save_blocks(&v);
                self.toast(format!("{} « {name} » retiré{} de la liste noire", if c { "Chaîne" } else { "Mot-clé" }, if c { "e" } else { "" }));
                r = r.min(v.len());
            }
            _ => {}
        }
        self.blk.0 = r;
        true
    }

    fn draw_block(&self, gl: &mut Gl, cx: f32) {
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        let t = "Liste noire";
        let tw = gl.measure(t, 40, 2);
        gl.text(t, cx - tw / 2.0, 252.0, 40, 2, FOC, 1200.0);
        // seule aide gardée : l'appui long, qu'on ne peut pas deviner
        let h = if self.set_in && self.blk.1.is_none() {
            "Bloquer une chaîne : appui long sur OK sur une de ses vidéos"
        } else {
            "Chaînes et mots-clés masqués partout (accueil, abonnements, recherche, suggestions)"
        };
        let hw = gl.measure(h, 22, 0).min(1160.0);
        gl.text(h, cx - hw / 2.0, 292.0, 22, 0, TXT, 1160.0);
        let v = self.blocks();
        let (rx, rw) = (cx - 500.0, 1000.0);
        let vis = 11;
        let r = self.blk.0.min(v.len());
        let first = if v.len() + 1 > vis { (r + 1).saturating_sub(vis) } else { 0 };
        let rng = first..(v.len() + 1).min(first + vis);
        for i in rng.clone() {
            gl.rrect(rx, 322.0 + 64.0 * (i - first) as f32, rw, 56.0, 28.0, OPT);
        }
        let to = rng.contains(&r).then(|| ([rx, 322.0 + 64.0 * (r - first) as f32, rw, 56.0], 28.0, 1.0));
        let hl = self.blk_set(gl, 3, to);
        for i in rng {
            let y = 322.0 + 64.0 * (i - first) as f32;
            let f = self.set_in && r == i;
            let c = ink(hl, FOC, [rx, y, rw, 56.0]);
            if i == 0 {
                gl.icon(ic::ADD, rx + 42.0, y + 28.0, 32, false, c);
                let lab = match &self.blk.1 {
                    Some(t) => format!("{t}▏"),
                    None => "Ajouter un mot-clé".into(),
                };
                gl.text(&lab, rx + 80.0, y + 37.0, 26, 1, c, rw - 120.0);
                continue;
            }
            let (ch, name) = &v[i - 1];
            gl.icon(if *ch { ic::ACCOUNT_CIRCLE } else { ic::SEARCH }, rx + 42.0, y + 28.0, 30, false, c);
            gl.text(name, rx + 80.0, y + 37.0, 26, 1, c, rw - 330.0);
            let k = if *ch { "Chaîne" } else { "Mot-clé" };
            let kw = gl.measure(k, 22, 0);
            gl.text(k, rx + rw - 40.0 - kw - if f { 50.0 } else { 0.0 }, y + 36.0, 22, 0, ink(hl, TXT, [rx, y, rw, 56.0]), 200.0);
            if f {
                gl.icon(ic::CLOSE, rx + rw - 40.0, y + 28.0, 30, false, c);
            }
        }
    }

    /// Page d'administration : haut/bas choisit la ligne ; OK sur un réglage ouvre ses choix, sur une action la
    /// lance (après confirmation si besoin) ; gauche ou Retour revient à la liste.
    fn key_admin(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        let n = self.adm.rows.len();
        if self.adm.conf {
            self.adm.conf = false;
            if ok {
                if let Some(ARow::Act { id, .. }) = self.adm.rows.get(self.adm.r) {
                    admin_req(&self.c, format!("/v1/admin/do?a={id}"), "Fait");
                }
            }
            return true;
        }
        if self.adm.pop {
            let Some(ARow::Choice { key, opts, .. }) = self.adm.rows.get(self.adm.r) else {
                self.adm.pop = false;
                return true;
            };
            match k {
                19 => self.adm.ps = self.adm.ps.saturating_sub(1),
                20 => self.adm.ps = (self.adm.ps + 1).min(opts.len().saturating_sub(1)),
                4 | 111 | 21 => self.adm.pop = false,
                _ if ok => {
                    if let Some(v) = opts.get(self.adm.ps).map(|o| o.1.clone()) {
                        admin_req(&self.c, format!("/v1/admin/set?k={key}&v={}", enc(&v)), "Réglage du serveur enregistré");
                        if let Some(ARow::Choice { cur, .. }) = self.adm.rows.get_mut(self.adm.r) {
                            *cur = v;
                        }
                    }
                    self.adm.pop = false;
                }
                _ => {}
            }
            return true;
        }
        match k {
            19 => self.adm.r = self.adm.r.saturating_sub(1),
            20 => self.adm.r = (self.adm.r + 1).min(n.saturating_sub(1)),
            4 | 111 | 21 => self.set_in = false,
            _ if ok => match self.adm.rows.get(self.adm.r) {
                Some(ARow::Choice { cur, opts, .. }) => {
                    self.adm.ps = opts.iter().position(|o| o.1 == *cur).unwrap_or(0);
                    self.adm.pop = true;
                }
                Some(ARow::Act { id, confirm, .. }) => {
                    if confirm.is_empty() {
                        admin_req(&self.c, format!("/v1/admin/do?a={id}"), "Fait");
                    } else {
                        self.adm.conf = true;
                    }
                }
                _ => {}
            },
            _ => {}
        }
        true
    }

    /// Page d'administration (colonne de droite des Paramètres) : droits, puis les lignes du serveur (réglage avec
    /// sa valeur en menu déroulant, information, action), sur le modèle de la page SponsorBlock.
    fn draw_admin(&self, gl: &mut Gl, cx: f32) {
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        const OFF: Rgba = [0.6, 0.6, 0.6, 1.0];
        const POP: Rgba = [0.16, 0.16, 0.16, 1.0];
        let a = &self.adm;
        let t = "Administration du serveur";
        let tw = gl.measure(t, 40, 2);
        gl.text(t, cx - tw / 2.0, 252.0, 40, 2, FOC, 1200.0);
        // droits (ou état du chargement), puis description de la ligne choisie
        let st = match a.st {
            2 => a.msg.clone(),
            3 => format!("Serveur : {}", a.msg),
            _ => String::new(),
        };
        let desc = match a.rows.get(a.r) {
            Some(ARow::Choice { desc, .. } | ARow::Act { desc, .. }) if self.set_in => desc.clone(),
            _ => String::new(),
        };
        let mut y = 292.0;
        for l in wrap(gl, &st, 22, if a.ok { 1 } else { 0 }, 1120.0, 3) {
            let w = gl.measure(&l, 22, 1);
            gl.text(&l, cx - w / 2.0, y, 22, if a.ok { 1 } else { 0 }, if a.ok { FOC } else { TXT }, 1120.0);
            y += 32.0;
        }
        if !desc.is_empty() {
            for l in wrap(gl, &desc, 20, 0, 1120.0, 2) {
                let w = gl.measure(&l, 20, 0);
                gl.text(&l, cx - w / 2.0, y, 20, 0, OFF, 1120.0);
                y += 28.0;
            }
        }
        let top = y + 8.0;
        let (rx, rw) = (cx - 570.0, 1140.0);
        let (px, pw) = (cx + 110.0, 460.0);
        let vis = (((1070.0 - top) / 64.0) as usize).max(1);
        let first = if a.rows.len() > vis { (a.r + 1).saturating_sub(vis).min(a.rows.len() - vis) } else { 0 };
        // fonds, sélection qui glisse (ligne d'information en translucide, choix, bouton), puis contenus
        let mut to = None;
        for (i, row) in a.rows.iter().enumerate().skip(first).take(vis) {
            let y = top + 64.0 * (i - first) as f32;
            let here = a.r == i;
            match row {
                ARow::Info(..) => {
                    if here {
                        to = Some(([rx, y, rw, 56.0], 28.0, 0.1));
                    }
                }
                ARow::Choice { .. } => {
                    gl.rrect(rx, y, rw, 56.0, 28.0, if here && self.set_in && !a.pop { [1.0, 1.0, 1.0, 0.1] } else { OPT });
                    gl.rrect(px, y + 4.0, pw, 48.0, 24.0, POP);
                    if here {
                        to = Some(([px, y + 4.0, pw, 48.0], 24.0, 1.0));
                    }
                }
                ARow::Act { button, .. } => {
                    gl.rrect(rx, y, rw, 56.0, 28.0, OPT);
                    let bw = gl.measure(button, 22, 1) + 60.0;
                    gl.rrect(rx + rw - bw - 6.0, y + 4.0, bw, 48.0, 24.0, POP);
                    if here {
                        to = Some(([rx + rw - bw - 6.0, y + 4.0, bw, 48.0], 24.0, 1.0));
                    }
                }
            }
        }
        let hl = self.blk_set(gl, 4, to);
        for (i, row) in a.rows.iter().enumerate().skip(first).take(vis) {
            let y = top + 64.0 * (i - first) as f32;
            match row {
                ARow::Info(t, v) => {
                    let (t, v) = (t.as_str(), v.as_str());
                    gl.text(t, rx + 30.0, y + 37.0, 24, 1, FOC, 560.0);
                    let vw = gl.measure(v, 22, 0).min(rw - 620.0);
                    gl.text(v, rx + rw - 30.0 - vw, y + 36.0, 22, 0, TXT, rw - 620.0);
                }
                ARow::Choice { title, cur, opts, .. } => {
                    let title = title.as_str();
                    gl.text(title, rx + 30.0, y + 37.0, 24, 1, FOC, px - rx - 50.0);
                    let lab = opts.iter().find(|o| o.1 == *cur).map_or(cur.as_str(), |o| o.0.as_str());
                    let tc = ink(hl, FOC, [px, y + 4.0, pw, 48.0]);
                    gl.text(lab, px + 24.0, y + 36.0, 22, 1, tc, pw - 76.0);
                    gl.icon(ic::EXPAND_MORE, px + pw - 32.0, y + 28.0, 28, false, tc);
                }
                ARow::Act { title, button, .. } => {
                    let (title, button) = (title.as_str(), button.as_str());
                    gl.text(title, rx + 30.0, y + 37.0, 24, 1, FOC, px - rx - 50.0);
                    let bw = gl.measure(button, 22, 1) + 60.0;
                    gl.text(button, rx + rw - bw + 24.0, y + 36.0, 22, 1, ink(hl, FOC, [rx + rw - bw - 6.0, y + 4.0, bw, 48.0]), bw);
                }
            }
        }
        if a.rows.len() > first + vis {
            let more = format!("+{}", a.rows.len() - first - vis);
            gl.text(&more, cx - 20.0, 1074.0, 22, 1, TXT, 80.0);
        }
        // menu des choix sous le réglage (au-dessus pour les dernières lignes)
        if self.set_in && a.pop {
            if let Some(ARow::Choice { cur, opts, .. }) = a.rows.get(a.r) {
                let y = top + 64.0 * (a.r - first) as f32;
                let mh = 16.0 + 60.0 * opts.len() as f32;
                let my = if y + 62.0 + mh > 1070.0 { y - 6.0 - mh } else { y + 62.0 };
                gl.rrect(px - 4.0, my, pw + 8.0, mh, 24.0, POP);
                let hl = self.blk(gl, &self.gpop, &self.gpopr, 3, None, Some(([px + 4.0, my + 8.0 + 60.0 * a.ps as f32, pw - 8.0, 56.0], 28.0, 1.0)));
                for (k, (l, v)) in opts.iter().enumerate() {
                    let iy = my + 8.0 + 60.0 * k as f32;
                    let tc = ink(hl, FOC, [px + 4.0, iy, pw - 8.0, 56.0]);
                    gl.text(l.as_str(), px + 26.0, iy + 37.0, 22, 1, tc, pw - 80.0);
                    if *v == *cur {
                        gl.icon(ic::CHECK, px + pw - 34.0, iy + 28.0, 28, false, tc);
                    }
                }
            }
        }
        // confirmation d'une action
        if a.conf {
            if let Some(ARow::Act { confirm, button, .. }) = a.rows.get(a.r) {
                let (confirm, button) = (confirm.as_str(), button.as_str());
                gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.6]);
                let (w, h) = (860.0, 300.0);
                let (x, y) = ((gl.w - w) / 2.0, (gl.h - h) / 2.0);
                gl.rrect(x, y, w, h, 28.0, [0.13, 0.13, 0.13, 1.0]);
                gl.text(confirm, x + 48.0, y + 84.0, 34, 1, WHITE, w - 96.0);
                let bw = gl.measure(button, 26, 1) + 56.0;
                gl.rrect(x + w - bw - 48.0, y + h - 104.0, bw, 60.0, 30.0, WHITE);
                gl.text(button, x + w - bw - 20.0, y + h - 64.0, 26, 1, BLACK, bw);
            }
        }
    }

    pub(super) fn pref(&self, k: &str) -> &str {
        self.prefs.get(k).map(|s| s.as_str()).unwrap_or("")
    }

    /// Capacités envoyées au serveur : celles imposées au lancement (tests), sinon d'après les réglages.
    pub(super) fn caps(&self) -> String {
        let at = match &self.a_force {
            Some((id, t)) if self.playing_id.as_deref() == Some(id.as_str()) || self.pending_play.as_ref().is_some_and(|p| p.0 == *id) => format!("&at={}", enc(t)),
            _ => String::new(),
        };
        self.caps_base() + &at
    }

    fn caps_base(&self) -> String {
        const DEF: &str = "c=av01,vp9,avc1&h=2160&fps=60&hdr=0&ac=opus,mp4a";
        if self.c.caps != DEF {
            return self.c.caps.clone();
        }
        let c = match self.pref("codec") {
            "vp9" => "vp9,avc1",
            "avc1" => "avc1",
            _ => "av01,vp9,avc1",
        };
        let h = match &self.q_force {
            Some((id, h)) if self.playing_id.as_deref() == Some(id.as_str()) || self.pending_play.as_ref().is_some_and(|p| p.0 == *id) => h.to_string(),
            // mémoire vidéo de la TV insuffisante pour la 4K (vue récemment) : 1080p au plus, sans essai voué à l'échec
            _ if self.hires_off.is_some_and(|t| t > Instant::now()) => match self.pref("quality").parse::<i32>().unwrap_or(0) {
                q if q > 0 && q <= 1080 => q.to_string(),
                _ => "1080".to_owned(),
            },
            _ => self.pref("quality").to_owned(),
        };
        format!("c={c}&h={h}&fps=60&hdr={}&ac=opus,mp4a&drc={}", (self.pref("hdr") != "0") as u8, (self.pref("drc") == "1") as u8)
    }

    /// Vitesse retenue pour une chaîne (1 si aucune).
    pub(super) fn chan_speed(&mut self, ch: &str) -> f32 {
        if self.ch_speed.is_none() {
            let m = std::fs::read_to_string(format!("{}/speeds.txt", self.c.files))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| l.rsplit_once('\t').and_then(|(c, v)| v.parse::<f32>().ok().map(|v| (c.to_owned(), v))))
                .collect();
            self.ch_speed = Some(m);
        }
        self.ch_speed.as_ref().and_then(|m| m.get(ch).copied()).filter(|v| *v > 0.2 && *v < 4.0).unwrap_or(1.0)
    }

    /// Retient la vitesse choisie pour la chaîne de la vidéo en cours (vitesse normale : oubliée).
    fn keep_chan_speed(&mut self, ch: &str, sp: f32) {
        if ch.is_empty() {
            return;
        }
        let _ = self.chan_speed(ch);
        let m = self.ch_speed.get_or_insert_default();
        if (sp - 1.0).abs() < 0.01 {
            m.remove(ch);
        } else {
            m.insert(ch.to_owned(), sp);
        }
        let s: String = m.iter().map(|(c, v)| format!("{}\t{v}\n", c.replace(['\t', '\n'], " "))).collect();
        let _ = std::fs::write(format!("{}/speeds.txt", self.c.files), s);
    }

    /// Éléments de l'écran de fin affichés (dernières secondes, ou vidéo terminée).
    pub(super) fn es_visible(&self) -> bool {
        if self.es.is_empty() {
            return false;
        }
        if self.ended {
            return true;
        }
        let pos = crate::play_pos_ms().unwrap_or(0);
        self.es.iter().any(|e| pos >= e.a && pos <= e.b)
    }

    /// Cibles de l'écran de fin : (indice, centre x, centre y) des éléments affichés, de la carte « À suivre »
    /// et du ✕ ; triées de haut en bas puis de gauche à droite.
    fn end_targets(&self) -> Vec<(usize, f32, f32)> {
        let pos = crate::play_pos_ms().unwrap_or(0);
        let mut v: Vec<(usize, f32, f32)> = self
            .es
            .iter()
            .enumerate()
            .filter(|(_, e)| self.ended || (pos >= e.a && pos <= e.b))
            .map(|(i, e)| {
                let (x, y, w) = (e.l * 1920.0, e.t * 1080.0, e.w * 1920.0);
                (i, x + w / 2.0, y + w / e.ar / 2.0)
            })
            .collect();
        v.sort_by(|a, b| (a.2 / 200.0).floor().total_cmp(&(b.2 / 200.0).floor()).then(a.1.total_cmp(&b.1)));
        // carte « À suivre » affichée : seulement elle et le ✕ (comme YouTube)
        if self.upnext.is_some() {
            return vec![(ES_CARD, 1631.0, 679.0), (ES_X, 1631.0, 938.0)];
        }
        v
    }

    /// « Reprendre la vidéo » : fin de la navigation, lecture relancée si on l'avait mise en pause, commandes du
    /// lecteur affichées et sélectionnées.
    fn es_leave(&mut self) {
        self.es_nav = false;
        if self.es_paused && self.paused {
            self.paused = crate::play_pause();
        }
        self.es_paused = false;
        self.ov_focus = PLAY;
        self.show_ov();
    }

    /// Touches de l'écran de fin : flèches entre les éléments, OK ouvre (vidéo, playlist) ou abonne (chaîne),
    /// Bas sans rien dessous ou Retour : « Reprendre la vidéo ». None : touche laissée au lecteur.
    fn key_end(&mut self, k: i32) -> Option<bool> {
        let t = self.end_targets();
        if t.is_empty() {
            self.es_nav = false;
            return None;
        }
        if !self.es_nav && self.upnext.is_none() {
            return None;
        }
        if !t.iter().any(|x| x.0 == self.es_foc) {
            self.es_foc = t[0].0;
        }
        let (_, cx, cy) = *t.iter().find(|x| x.0 == self.es_foc)?;
        match k {
            19..=22 => {
                // élément le plus proche dans la direction (axe principal + 2 × axe secondaire)
                let best = t
                    .iter()
                    .filter(|x| x.0 != self.es_foc)
                    .filter_map(|&(i, x, y)| {
                        let (dx, dy) = (x - cx, y - cy);
                        let ok = match k {
                            19 => dy < -10.0,
                            20 => dy > 10.0,
                            21 => dx < -10.0,
                            _ => dx > 10.0,
                        };
                        let d = if matches!(k, 19 | 20) { dy.abs() + 2.0 * dx.abs() } else { dx.abs() + 2.0 * dy.abs() };
                        ok.then_some((i, d))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                match best {
                    Some((i, _)) => self.es_foc = i,
                    // rien plus bas : « Reprendre la vidéo »
                    None if k == 20 && !self.ended && self.upnext.is_none() => self.es_leave(),
                    None => {}
                }
                Some(true)
            }
            23 | 66 | 96 => {
                match self.es_foc {
                    ES_CARD => {
                        if let Some((it, ..)) = self.upnext.take() {
                            self.play_next(it.id);
                        }
                    }
                    ES_X => {
                        self.upnext = None;
                        self.up_skip = self.playing_id.clone();
                        self.es_nav = false;
                        self.es_foc = 0;
                    }
                    i => {
                        let Some(e) = self.es.get(i).cloned() else { return Some(true) };
                        if e.kind == 2 {
                            // chaîne : comme YouTube, seulement l'abonnement
                            self.toggle_sub(&e.id);
                        } else {
                            self.upnext = None;
                            self.es_nav = false;
                            self.play_next(e.id);
                        }
                    }
                }
                Some(true)
            }
            4 | 111 if self.upnext.is_some() => {
                self.upnext = None;
                self.up_skip = self.playing_id.clone();
                self.es_nav = false;
                self.es_foc = 0;
                Some(true)
            }
            // vidéo terminée : Retour ferme la navigation (un second Retour quitte la vidéo)
            4 | 111 if self.es_nav && self.ended => {
                self.es_nav = false;
                Some(true)
            }
            4 | 111 if self.es_nav && !self.ended => {
                self.es_leave();
                Some(true)
            }
            _ => None,
        }
    }

    /// Logo « Music » de YouTube Music (assets/ytmusic.png, 168×64, relevé sur l'appli TV, opaque sur le fond de page), chargé une fois.
    pub(super) fn music_logo(&mut self, gl: &mut Gl) -> u32 {
        if let Some(t) = self.mlogo {
            return t;
        }
        let t = png_tex(gl, include_bytes!("../assets/ytmusic.png"));
        self.mlogo = Some(t);
        t
    }

    /// Logo d'Ultimate Smart Tube : simple (assets/logo.png, 192×192) ou combiné avec le nom
    /// (assets/logo_full.png, 195×64, fond transparent), chargé une fois.
    pub(super) fn logo(&self, gl: &mut Gl, full: bool) -> u32 {
        let c = if full { &self.logo_f } else { &self.logo_s };
        if c.get() == 0 {
            c.set(png_tex(gl, if full { include_bytes!("../assets/logo_full.png") } else { include_bytes!("../assets/logo.png") }));
        }
        c.get()
    }

    /// Logo de Google (assets/google.png), chargé une fois.
    pub(super) fn logo_google(&self, gl: &mut Gl) -> u32 {
        if self.logo_g.get() == 0 {
            self.logo_g.set(png_tex(gl, include_bytes!("../assets/google.png")));
        }
        self.logo_g.get()
    }

    /// Icône « croix directionnelle » (assets/dpad.png, dessinée d'après l'appli YouTube), chargée une fois.
    pub(super) fn dpad_tex(&mut self, gl: &mut Gl) -> u32 {
        if let Some(t) = self.dpad {
            return t;
        }
        let t = png_tex(gl, include_bytes!("../assets/dpad.png"));
        self.dpad = Some(t);
        t
    }
}

/// Texture d'une image PNG incluse (alpha prémultiplié pour le mélange de l'interface) ; 0 si illisible.
fn png_tex(gl: &mut Gl, bytes: &[u8]) -> u32 {
    {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND);
        let t = match dec.read_info() {
            Ok(mut rd) => {
                let mut buf = vec![0u8; rd.output_buffer_size()];
                match rd.next_frame(&mut buf) {
                    Ok(info) => {
                        // alpha prémultiplié (mélange de l'interface)
                        for px in buf.chunks_exact_mut(4) {
                            let a = px[3] as u32;
                            for c in &mut px[..3] {
                                *c = ((*c as u32 * a + 127) / 255) as u8;
                            }
                        }
                        gl.tex_rgba(info.width as i32, info.height as i32, &buf)
                    }
                    Err(_) => 0,
                }
            }
            Err(_) => 0,
        };
        t
    }
}

impl St {

    /// Carte « À suivre » : apparaît quand il reste autant de secondes que le réglage (lecture automatique,
    /// hors direct, boucle et minuteur « fin de la vidéo ») ; à l'échéance, la vidéo suivante démarre tout de suite.
    /// Revenir en arrière dans la vidéo la retire.
    pub(super) fn upnext_tick(&mut self, dirty: &mut bool) {
        let Some(p) = self.playing.as_ref() else {
            self.upnext = None;
            return;
        };
        let (live, dur) = (p.live, p.dur);
        let pos = crate::play_pos_ms().unwrap_or(0);
        let cd = self.pref("next_cd").parse::<i64>().unwrap_or(8).clamp(1, 60) * 1000;
        // retour en arrière après la fin (la dernière image restait affichée) : la lecture reprend
        if self.ended && dur > 0 && crate::play_pos_ms().is_some_and(|p| p > 0 && p < dur - 3000) {
            self.ended = false;
            self.es_nav = false;
            *dirty = true;
        }
        if let Some((it, at, stop)) = self.upnext.clone() {
            if !stop && !self.ended && dur > 0 && pos < dur - cd - 2000 {
                // retour en arrière : plus de compte à rebours
                self.upnext = None;
                *dirty = true;
            } else if !stop && Instant::now() >= at {
                self.upnext = None;
                self.play_next(it.id);
                *dirty = true;
            } else if !stop {
                *dirty = true;
            }
            return;
        }
        if live || dur <= 0 || self.pref("autoplay") != "1" || self.reel || self.sleep_end || self.ended {
            return;
        }
        if self.looping.is_some() && self.looping == self.playing_id {
            return;
        }
        if self.up_skip.is_some() && self.up_skip == self.playing_id {
            return;
        }
        let left = dur - pos;
        if left > cd || left < 300 || self.paused {
            return;
        }
        // suivante : la file (playlist, cast), sinon la proposition de YouTube
        let at_q = self.playing_id.as_deref() == self.queue.get(self.qpos).map(|s| s.as_str());
        // playlist en boucle : après la dernière, la première
        let wrap = self.pl_loop && at_q && self.queue.len() > 1 && self.qpos + 1 == self.queue.len();
        let next = if wrap {
            self.queue.first().cloned()
        } else if self.qpos + 1 < self.queue.len() && at_q {
            self.queue.get(self.qpos + 1).cloned()
        } else {
            self.sugg_auto.clone().or_else(|| self.sugg.first().map(|x| x.id.clone()))
        };
        let Some(id) = next else { return };
        let it = self.sugg.iter().find(|x| x.id == id).cloned().or_else(|| self.find_item(&id)).unwrap_or_else(|| Item { id: id.clone(), ..Default::default() });
        if wrap {
            self.qpos = 0;
        } else if self.queue.get(self.qpos + 1) == Some(&id) {
            self.qpos += 1;
        }
        let nav = self.es_nav;
        self.upnext = Some((it, Instant::now() + Duration::from_millis(left as u64), nav));
        if !nav {
            self.es_foc = ES_CARD;
        }
        *dirty = true;
    }

    /// Chaîne abonnée ? (connu pour la chaîne de la vidéo en cours)
    fn es_subbed(&self, ch: &str) -> bool {
        self.info.as_ref().is_some_and(|i| i.ch == ch && i.subbed)
    }

    /// Texte avec une ombre (lisible sur l'image de la vidéo), comme l'appli YouTube.
    fn text_sh(gl: &mut Gl, s: &str, x: f32, y: f32, px: u16, f: u8, c: Rgba, w: f32) -> f32 {
        gl.text(s, x + 2.0, y + 2.0, px, f, [0.0, 0.0, 0.0, 0.55], w);
        gl.text(s, x, y, px, f, c, w)
    }

    /// Éléments de l'écran de fin, à leur place dans l'image, comme l'appli YouTube : vidéo et playlist en
    /// miniature bordée de gris (blanc si sélectionnée), titre en haut, durée ou bandeau « N vidéos » ; chaîne en
    /// rond, et sélectionnée : panneau sombre à gauche avec son nom et « S'ABONNER ». En bas : « Liens dans la
    /// vidéo » (Haut pour y aller) ou « Reprendre la vidéo ».
    pub(super) fn draw_endscreen(&mut self, gl: &mut Gl) {
        if !self.es_visible() {
            return;
        }
        let act = self.ended || self.es_nav || self.upnext.is_some();
        // commandes du lecteur affichées : les éléments s'effacent (pas par-dessus les commandes)
        if self.aov.v > 0.01 && !self.es_nav && self.upnext.is_none() {
            return;
        }
        let pos = crate::play_pos_ms().unwrap_or(0);
        let a = gl.alpha;
        gl.alpha = 1.0;
        const GRAY: Rgba = [0.55, 0.55, 0.55, 1.0];
        for (i, e) in self.es.clone().iter().enumerate() {
            if !self.ended && !(pos >= e.a && pos <= e.b) {
                continue;
            }
            let (x, y, w) = (e.l * 1920.0, e.t * 1080.0, e.w * 1920.0);
            let h = w / e.ar;
            let foc = act && self.es_foc == i && self.es_nav && self.upnext.is_none();
            if e.kind == 2 {
                self.want_avatar(&e.id);
                let r = w / 2.0;
                if foc {
                    // panneau sombre qui part de l'avatar vers la gauche : nom + bouton d'abonnement
                    // vers la gauche comme YouTube ; vers la droite si la chaîne est trop près du bord gauche
                    let left = x - w * 1.12 >= 20.0;
                    let (px, py, pw, ph) = if left { (x - w * 1.12, y - w * 0.09, w * 2.17, w * 1.1) } else { (x - w * 0.05, y - w * 0.09, w * 2.17, w * 1.1) };
                    gl.rect(px, py, pw, ph, [0.12, 0.12, 0.12, 0.92]);
                    let tx = if left { px + 56.0 } else { x + w + 40.0 };
                    gl.text(&e.title, tx, py + ph * 0.36, 32, 2, WHITE, w * 1.0);
                    let sub = self.es_subbed(&e.id);
                    let label = if sub { "ABONNÉ" } else { "S'ABONNER" };
                    let bw = gl.measure(label, 22, 2) + 66.0;
                    let (bx, by) = (if left { px + 96.0 } else { tx + 40.0 }, py + ph * 0.5);
                    gl.rrect(bx, by, bw, 70.0, 35.0, if sub { [0.3, 0.3, 0.3, 1.0] } else { FOC });
                    gl.text(label, bx + 33.0, by + 44.0, 22, 2, if sub { WHITE } else { BLACK }, bw);
                }
                match self.avatars.get(&e.id) {
                    Some(&t) => gl.rimage(t, x, y, w, w, r, 1.0),
                    None => gl.circle(x + r, y + r, r, [0.2, 0.2, 0.2, 1.0]),
                }
                gl.ring(x - 2.0, y - 2.0, w + 4.0, w + 4.0, r + 2.0, 9.0, if foc { [0.25, 0.25, 0.25, 1.0] } else { GRAY });
                continue;
            }
            let r = 18.0;
            match self.tex.get(&e.id) {
                Some(&t) => gl.rimage(t, x, y, w, h, r, 1.0),
                None => gl.rrect(x, y, w, h, r, [0.15, 0.15, 0.15, 1.0]),
            }
            if e.kind == 1 {
                gl.rect(x + 8.0, y + h - 62.0, w - 16.0, 54.0, [0.0, 0.0, 0.0, 0.6]);
                gl.icon(ic::PLAYLIST_PLAY, x + 34.0, y + h - 35.0, 28, false, WHITE);
                gl.text(&e.meta, x + 58.0, y + h - 22.0, 28, 0, WHITE, w - 70.0);
            }
            // titre : blanc, ombré, deux lignes au plus, en haut à gauche
            let lines = wrap(gl, &e.title, 27, 0, w - 44.0, 2);
            for (k, l) in lines.iter().enumerate() {
                Self::text_sh(gl, l, x + 20.0, y + 46.0 + 42.0 * k as f32, 27, 0, WHITE, w - 40.0);
            }
            if e.kind == 0 && !e.meta.is_empty() {
                let bw = gl.measure(&e.meta, 22, 2) + 14.0;
                gl.rrect(x + w - bw - 16.0, y + h - 48.0, bw, 32.0, 5.0, [0.0, 0.0, 0.0, 0.8]);
                gl.text(&e.meta, x + w - bw - 9.0, y + h - 24.0, 22, 2, WHITE, bw);
            }
            gl.ring(x - 2.0, y - 2.0, w + 4.0, h + 4.0, r + 2.0, 9.0, if foc { FOC } else { GRAY });
        }
        // aide en bas (pas pendant le compte à rebours : la carte prend le relais)
        if self.upnext.is_none() {
            if self.es_nav && self.ended {
                // vidéo terminée : rien à reprendre
            } else if self.es_nav {
                let t = "Reprendre la vidéo";
                let tw = gl.measure(t, 26, 0);
                Self::text_sh(gl, t, 960.0 - tw / 2.0, 990.0, 26, 0, WHITE, 600.0);
                // chevron vers le bas
                for k in 0..6 {
                    let k = k as f32;
                    gl.rect(950.0 + k * 2.0, 1012.0 + k * 2.0, 3.0, 3.0, WHITE);
                    gl.rect(968.0 - k * 2.0, 1012.0 + k * 2.0, 3.0, 3.0, WHITE);
                }
            } else {
                // dégradé noir depuis le bas, croix directionnelle (haut en blanc), « Liens dans la vidéo »
                gl.grad(0.0, 760.0, 1920.0, 220.0, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.9]);
                gl.rect(0.0, 980.0, 1920.0, 100.0, [0.0, 0.0, 0.0, 0.9]);
                let t = self.dpad_tex(gl);
                gl.image_rgba(t, 96.0, 947.0, 60.0, 60.0, 1.0);
                gl.text("Liens dans la vidéo", 173.0, 988.0, 28, 0, WHITE, 600.0);
            }
        }
        gl.alpha = a;
    }

    /// Compte à rebours de la vidéo suivante, comme l'appli YouTube : « À suivre dans N » au-dessus d'une carte
    /// (miniature, durée), titre et chaîne dessous, bouton ✕ ; la carte est sélectionnée d'office.
    pub(super) fn draw_upnext(&self, gl: &mut Gl) {
        let Some((it, t0, stop)) = &self.upnext else { return };
        let left = t0.saturating_duration_since(Instant::now()).as_secs_f32().ceil().max(1.0) as u64;
        let a = gl.alpha;
        gl.alpha = 1.0;
        // le reste de l'écran (vidéo, éléments du créateur) est assombri : la carte ressort
        gl.rect(0.0, 0.0, 1920.0, 1080.0, [0.0, 0.0, 0.0, 0.62]);
        let (x, y, w, h) = (1428.0, 565.0, 406.0, 228.0);
        let cx = x + w / 2.0;
        let label = if *stop { "À suivre".to_owned() } else { format!("À suivre dans  {left}") };
        let lw = gl.measure(&label, 22, 0);
        gl.text(&label, cx - lw / 2.0, y - 22.0, 22, 0, WHITE, w);
        match self.tex.get(&it.id) {
            Some(&t) => gl.rimage(t, x, y, w, h, 14.0, 1.0),
            None => gl.rrect(x, y, w, h, 14.0, [0.15, 0.15, 0.15, 1.0]),
        }
        if !it.dur.is_empty() {
            let bw = gl.measure(&it.dur, 20, 1) + 14.0;
            gl.rrect(x + w - bw - 12.0, y + h - 40.0, bw, 28.0, 4.0, [0.0, 0.0, 0.0, 0.8]);
            gl.text(&it.dur, x + w - bw - 5.0, y + h - 19.0, 20, 1, WHITE, bw);
        }
        gl.text(&it.title, x + 6.0, y + h + 52.0, 24, 2, WHITE, w - 12.0);
        let chw = gl.measure(&it.ch, 22, 0).min(w);
        gl.text(&it.ch, cx - chw / 2.0, y + h + 88.0, 22, 0, [0.75, 0.75, 0.75, 1.0], w);
        // cadre de sélection qui glisse de la carte au ✕ (taille et arrondi suivent) ; le ✕ se remplit en blanc
        let xr = [cx - 34.0, y + h + 111.0, 68.0, 68.0];
        let cr = [x - 8.0, y - 8.0, w + 16.0, h + 16.0];
        let to = match self.es_foc {
            ES_CARD => Some(cr),
            ES_X => Some(xr),
            _ => None,
        };
        let g = to.map(|t| self.gend.get(1, t));
        if to.is_none() {
            self.gend.reset();
        }
        let k = cover_k(g, xr);
        gl.circle(cx, y + h + 145.0, 34.0, super::mix([0.2, 0.2, 0.2, 0.9], FOC, k));
        gl.icon(ic::CLOSE, cx, y + h + 145.0, 32, false, super::mix(WHITE, BLACK, k));
        if let Some(g) = g {
            let t = ((cr[3] - g[3]) / (cr[3] - xr[3])).clamp(0.0, 1.0);
            gl.ring(g[0], g[1], g[2], g[3], 22.0 + 12.0 * t, 8.0, FOC);
        }
        gl.alpha = a;
    }

    /// Horloge (Paramètres → Horloge) : « 14:05 », alignée à droite sur `xr`.
    /// Un point des graphes de « Stats pour les nerds » (chaque seconde).
    pub(super) fn geek_sample(&mut self) {
        let st = crate::play::STATS.lock().unwrap().clone().unwrap_or_default();
        let dl = crate::play::DL_BYTES.load(std::sync::atomic::Ordering::Relaxed);
        let net = if self.geek_dl == 0 { 0.0 } else { dl.saturating_sub(self.geek_dl) as f32 / 1024.0 };
        self.geek_dl = dl;
        let buf = self.geek_buf_s(&st);
        self.geek_hist.push_back((st.dl * 8000.0, net, buf));
        self.geek_n += 1;
        while self.geek_hist.len() > 18 {
            self.geek_hist.pop_front();
        }
        if self.geek_cpn.is_empty() {
            // identifiant de lecture façon YouTube (20 caractères en groupes de 4)
            const A: &[u8] = b"0123456789ABCDEFGHJKLMNPQRSTUVWXYZ";
            let mut x = (crate::now_ns() as u64) ^ 0x9E37_79B9_7F4A_7C15;
            self.geek_cpn = (0..20)
                .map(|i| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    let c = A[(x % A.len() as u64) as usize] as char;
                    if i % 4 == 3 && i < 19 { format!("{c} ") } else { c.to_string() }
                })
                .collect();
        }
    }

    /// Secondes de vidéo d'avance dans le tampon (octets en attente / débit moyen du flux).
    fn geek_buf_s(&self, st: &crate::play::Stats) -> f32 {
        let id = self.playing_id.clone().unwrap_or_default();
        let (clen, dur) = self.res.get(&id).map_or((0, 0), |r| (r.0.vclen, r.0.dur));
        if clen == 0 || dur <= 0 {
            return 0.0;
        }
        st.buf_kb as f32 * 1024.0 / (clen as f32 / (dur as f32 / 1000.0))
    }

    /// « Stats pour les nerds » (⚙ du lecteur), comme l'appli YouTube : cadre noir à 80 % calé à droite (x 1825,
    /// haut 96), libellés anglais en gras 24 px alignés à droite sur 1080, valeurs à 1101, une ligne toutes les
    /// 28 px, graphes 80 + 208 px (bleu sur vert d'eau ; activité réseau sur noir).
    pub(super) fn draw_geek(&self, gl: &mut Gl) {
        if !self.geek || self.playing.is_none() {
            return;
        }
        let st = crate::play::STATS.lock().unwrap().clone().unwrap_or_default();
        let id = self.playing_id.clone().unwrap_or_default();
        let r = self.res.get(&id).map(|r| r.0.clone()).unwrap_or_default();
        let itag = |u: &str| crate::net::param(u, "itag").unwrap_or("?").to_owned();
        let fps = if r.fps > 0 { r.fps } else { st.fps.round() as i32 };
        let res = format!("{}x{}@{fps}", st.w, st.h);
        let gain = f32::from_bits(crate::play::GAIN.load(std::sync::atomic::Ordering::Relaxed));
        let color = match r.color {
            1 => "bt2020 / smpte2084",
            2 => "bt2020 / arib-std-b67",
            _ => "bt709 / bt709",
        };
        let date = date_str();
        let buf = self.geek_buf_s(&st);
        let host = if r.v.is_empty() { String::new() } else { crate::net::split(&r.v).0 };
        let pos = crate::play_pos_ms().unwrap_or(0) as f32 / 1000.0;
        let rows: Vec<(&str, String)> = vec![
            ("Video ID / sCPN", format!("{id} / {}", self.geek_cpn)),
            ("Viewport / Frames", format!("1920x1080*1.00 / {} dropped of {}", st.drop, st.frames)),
            ("Current / Optimal Res", format!("{res} / {res}")),
            (
                "Volume / Normalized",
                format!("100%/{}%{} (cont.{:.1}dB tgt.-14.0dB)", (gain * 100.0).round() as i32, if self.pref("drc") == "1" { " DRC" } else { "" }, -14.0 + r.loud),
            ),
            ("Codecs", format!("{} ({}) / {} ({})", if r.vcodec.is_empty() { st.mime.trim_start_matches("video/") } else { r.vcodec.as_str() }, itag(&r.v), r.acodec, itag(&r.a))),
            ("Color", color.to_owned()),
            ("Connection Speed", format!("{:.0} Kbps", st.dl * 8000.0)),
            ("Network Activity", format!("{:.0} KB", self.geek_hist.back().map_or(0.0, |h| h.1))),
            ("Buffer Health", format!("{buf:.2} s")),
            ("Mystery Text", format!("UST, {}, t:{pos:.2} b:{:.2}-{:.2}, srv:{host}", if st.tun { "tunneled" } else { "sync" }, pos, pos + buf)),
            ("Date", date),
        ];
        const GW: f32 = 4.0 + 288.0 + 12.0;
        let lw = rows.iter().map(|(l, _)| gl.measure(l, 24, 2)).fold(0.0f32, f32::max);
        let vw = rows
            .iter()
            .enumerate()
            .map(|(i, (_, v))| if (6..=8).contains(&i) { GW + gl.measure(v, 24, 0) } else { gl.measure(v, 24, 0) })
            .fold(0.0f32, f32::max)
            .min(1100.0);
        // calé à droite ; menu Paramètres ouvert : à gauche (x 96), comme YouTube
        let width = 4.0 + vw + 21.0 + lw + 20.0;
        let (left, top) = if self.sheet != 0 { (96.0, 96.0) } else { (1825.0 - width, 96.0) };
        let right = left + width;
        let lx = left + 20.0 + lw;
        let vx = lx + 21.0;
        let a = gl.alpha;
        gl.alpha = 1.0;
        gl.rect(left, top, right - left, 28.2 * rows.len() as f32 + 10.0, [0.0, 0.0, 0.0, 0.8]);
        const TEAL: Rgba = [0.4, 0.761, 0.647, 1.0];
        const BLUE: Rgba = [0.196, 0.533, 0.741, 1.0];
        const PALE: Rgba = [0.671, 0.867, 0.643, 1.0];
        for (i, (l, v)) in rows.iter().enumerate() {
            let y = top + 22.0 + 28.2 * i as f32;
            let w = gl.measure(l, 24, 2);
            gl.text(l, lx - w, y, 24, 2, FOC, w + 4.0);
            if (6..=8).contains(&i) {
                // graphe de 288 px rempli par la droite, un point par seconde (18 points), comme YouTube : vitesse
                // sur fond vert d'eau, activité réseau et tampon sur noir là où il n'y a pas encore de mesure
                let k = i - 6;
                let hist: Vec<f32> = self.geek_hist.iter().map(|h| [h.0, h.1, h.2][k]).collect();
                let max = hist.iter().copied().fold(1.0f32, f32::max);
                let (gx, gy, gw, gh) = (vx + 4.0, y - 19.0, 288.0, 24.0);
                gl.rect(gx, gy, gw, gh, if k == 0 { TEAL } else { [0.0, 0.0, 0.0, 1.0] });
                // graphe circulaire comme YouTube : le point n va dans la case n % 18, un vide de 8 px marque
                // la position d'écriture (il avance d'une case par seconde)
                let cw = gw / 18.0;
                let n = self.geek_n as usize;
                for (j, val) in hist.iter().rev().take(18).enumerate() {
                    let slot = (n + 18 - 1 - j) % 18;
                    let cx = gx + cw * slot as f32;
                    match k {
                        1 => {
                            let hh = gh * (val / max).clamp(0.0, 1.0);
                            gl.rect(cx, gy + gh - hh, cw, hh, TEAL);
                            gl.rect(cx, gy + gh - hh, cw * 0.5, hh * 0.7, PALE);
                        }
                        _ => {
                            if k == 2 {
                                gl.rect(cx, gy, cw, gh, TEAL);
                            }
                            let hh = gh * (val / (max * 1.6)).clamp(0.0, 1.0);
                            gl.rect(cx, gy + gh - hh, cw, hh, BLUE);
                        }
                    }
                }
                let gap = gx + cw * (n % 18) as f32;
                gl.rect(gap, gy, 8.0f32.min(gx + gw - gap), gh, [0.0, 0.0, 0.0, 1.0]);
                gl.text(v, vx + GW, y, 24, 0, FOC, 400.0);
            } else {
                gl.text(v, vx, y, 24, 0, FOC, vw + 10.0);
            }
        }
        gl.alpha = a;
    }

    /// Heure en haut à droite (calée à droite sur xr) ; ombrée quand elle est posée sur la vidéo.
    /// Fête du moment pour les décorations du cadre des cartes : 1 Noël (1er au 25 décembre), 2 Nouvel An
    /// (31 décembre et 1er janvier) ; réglage « Décorations festives » (désactivées, ou une fête forcée pour la voir).
    pub(super) fn festive(&self) -> u8 {
        match self.pref("deco") {
            "0" => 0,
            "xmas" => 1,
            "ny" => 2,
            _ => match local_md() {
                (12, d) if d <= 25 => 1,
                (12, 31) | (1, 1) => 2,
                _ => 0,
            },
        }
    }

    /// Décorations festives autour de la carte sélectionnée (dessinées par-dessus son cadre, sans animation) :
    /// Noël : guirlande d'ampoules, sapin, sucre d'orge, cadeau ; Nouvel An : guirlande dorée, champagne, confettis.
    pub(super) fn draw_deco(&self, gl: &mut Gl) {
        let kind = self.festive();
        if kind == 0 || self.rail || self.menu.is_some() {
            return;
        }
        let Some((_, x, y, w, h)) = self.foc_card.borrow().clone() else { return };
        let a = gl.alpha;
        // cadre : 8 px autour de la miniature
        let (x0, y0, x1, y1) = (x - 9.0, y - 9.0, x + w + 9.0, y + h + 9.0);
        // guirlande : fil qui pend entre des crochets le long du bord haut, ampoules accrochées au fil
        let (wire, bulbs): (Rgba, &[Rgba]) = if kind == 1 {
            ([0.08, 0.32, 0.12, 1.0], &[[0.95, 0.15, 0.15, 1.0], [1.0, 0.8, 0.15, 1.0], [0.15, 0.75, 0.3, 1.0], [0.25, 0.55, 1.0, 1.0]])
        } else {
            ([0.85, 0.68, 0.2, 1.0], &[[1.0, 0.84, 0.3, 1.0], [0.93, 0.93, 0.97, 1.0], [1.0, 0.72, 0.15, 1.0]])
        };
        let spans = ((x1 - x0) / 150.0).round().max(2.0) as usize;
        let sw = (x1 - x0) / spans as f32;
        let sag = 16.0f32;
        let wy = |t: f32| y0 + sag * (4.0 * t * (1.0 - t));
        let mut prev = (x0, y0);
        let steps = 10;
        for sp in 0..spans {
            for k in 1..=steps {
                let t = k as f32 / steps as f32;
                let p = (x0 + sw * (sp as f32 + t), wy(t));
                gl.line(prev, p, 3.0, wire);
                prev = p;
            }
        }
        let nb = spans * 4;
        for i in 0..nb {
            let t = (i as f32 + 0.5) / 4.0;
            let (sp, u) = (t.floor(), t.fract());
            let bx = x0 + sw * (sp + u);
            let by = wy(u) + 3.0;
            let c = bulbs[i % bulbs.len()];
            gl.rect(bx - 3.0, by - 1.0, 6.0, 5.0, [0.35, 0.35, 0.35, 1.0]);
            // halo léger, ampoule, reflet
            gl.circle(bx, by + 11.0, 12.0, [c[0], c[1], c[2], 0.22]);
            gl.circle(bx, by + 11.0, 7.0, c);
            gl.circle(bx - 2.0, by + 8.5, 2.2, [1.0, 1.0, 1.0, 0.7]);
        }
        if kind == 1 {
            // sapin en bas à gauche, cadeau en bas à droite
            gl.text("🎄", x0 - 30.0, y1 + 14.0, 52, 0, WHITE, 120.0);
            gl.text("🎁", x1 - 26.0, y1 + 12.0, 42, 0, WHITE, 120.0);
            // sucre d'orge en haut à droite : rayures rouges et blanches, crosse vers la gauche
            let (cx, top, bot) = (x1 + 4.0, y0 - 14.0, y0 + 54.0);
            let mut pts: Vec<(f32, f32)> = Vec::new();
            for k in 0..=8 {
                pts.push((cx, bot - (bot - top) * k as f32 / 8.0));
            }
            for k in 1..=8 {
                let an = std::f32::consts::PI * k as f32 / 8.0;
                pts.push((cx - 11.0 + 11.0 * an.cos(), top - 11.0 * an.sin()));
            }
            for (i, p) in pts.windows(2).enumerate() {
                gl.line(p[0], p[1], 8.0, if i % 2 == 0 { [0.9, 0.1, 0.15, 1.0] } else { WHITE });
                gl.circle(p[1].0, p[1].1, 4.0, if i % 2 == 0 { [0.9, 0.1, 0.15, 1.0] } else { WHITE });
            }
        } else {
            gl.text("🍾", x0 - 28.0, y0 + 30.0, 46, 0, WHITE, 120.0);
            gl.text("🥂", x1 - 22.0, y0 + 30.0, 42, 0, WHITE, 120.0);
            gl.text("✨", x1 - 20.0, y1 + 12.0, 36, 0, WHITE, 120.0);
            // confettis sur le pourtour (positions fixes)
            const CF: [Rgba; 5] = [[1.0, 0.84, 0.3, 1.0], [1.0, 0.3, 0.5, 1.0], [0.3, 0.75, 1.0, 1.0], [0.6, 0.9, 0.3, 1.0], [0.95, 0.95, 0.95, 1.0]];
            let per = 2.0 * ((x1 - x0) + (y1 - y0));
            for i in 0..22 {
                let mut d = per * ((i as f32 * 0.618_034).fract());
                let jit = ((i * 37 % 11) as f32 - 5.0) * 1.6;
                let (px, py) = if d < x1 - x0 {
                    (x0 + d, y1 + 8.0 + jit)
                } else {
                    d -= x1 - x0;
                    if d < y1 - y0 {
                        (if i % 2 == 0 { x0 - 10.0 + jit } else { x1 + 10.0 + jit }, y0 + d)
                    } else {
                        d -= y1 - y0;
                        (x0 + (d % (x1 - x0)), y1 + 14.0 + jit)
                    }
                };
                let an = i as f32 * 1.3;
                let (dx, dy) = (an.cos() * 5.0, an.sin() * 5.0);
                gl.line((px - dx, py - dy), (px + dx, py + dy), 4.0, CF[i % CF.len()]);
            }
        }
        gl.alpha = a;
    }

    pub(super) fn draw_clock(&self, gl: &mut Gl, xr: f32, y: f32, shadow: bool) {
        let (h, m) = local_hm();
        let t = format!("{h:02}:{m:02}");
        let w = gl.measure(&t, 44, 1);
        if shadow {
            Self::text_sh(gl, &t, xr - w, y, 44, 1, [0.95, 0.95, 0.95, 1.0], 260.0);
        } else {
            gl.text(&t, xr - w, y, 44, 1, [0.93, 0.93, 0.93, 1.0], 260.0);
        }
    }

    /// Filtres de contenu (Paramètres → Filtres) : Shorts, vidéos déjà vues, directs, durée minimale.
    /// Les rangées vides après filtrage disparaissent.
    /// `place` : rubrique (filtre « vidéo entière ») ; chaînes et suggestions : ce filtre seulement.
    pub(super) fn filt(&self, rows: Vec<Row>, place: &str) -> Vec<Row> {
        let only_sb = matches!(place, "chan" | "sugg");
        let (shorts, seen, live) = (self.pref("f_shorts") == "1" && !only_sb, self.pref("f_seen") == "1" && !only_sb, self.pref("f_live") == "1" && !only_sb);
        let min: u64 = if only_sb { 0 } else { self.pref("f_min").parse().unwrap_or(0) };
        // liste noire : chaînes (nom exact) et mots-clés (dans le titre), sans tenir compte des accents
        let bl = if only_sb { vec![] } else { self.blocks() };
        let bch: Vec<String> = bl.iter().filter(|b| b.0).map(|b| fold(&b.1)).collect();
        let bw: Vec<String> = bl.iter().filter(|b| !b.0).map(|b| fold(&b.1)).filter(|w| !w.is_empty()).collect();
        let sbh = SBV_CATS.iter().any(|c| !self.sbv(c.0).1.is_empty());
        if (only_sb || (!shorts && !seen && !live && min == 0 && bl.is_empty())) && !sbh {
            return rows;
        }
        let full = |x: &Item| self.sb_hide(&x.id, place);
        let blocked = |x: &Item| {
            (!bch.is_empty() && !x.ch.is_empty() && bch.contains(&fold(&x.ch))) || (!bw.is_empty() && {
                let t = fold(&x.title);
                bw.iter().any(|w| t.contains(w.as_str()))
            })
        };
        // « 1:02:03 » -> secondes (0 si inconnue : la carte est gardée)
        let secs = |d: &str| d.split(':').try_fold(0u64, |a, x| x.trim().parse::<u64>().ok().map(|v| a * 60 + v)).unwrap_or(0);
        rows.into_iter()
            .filter(|r| !(shorts && r.title.trim().eq_ignore_ascii_case("shorts")))
            .map(|mut r| {
                r.items.retain(|x| {
                    // chaînes, playlists, tuiles de la Bibliothèque : jamais filtrées (sauf une chaîne bloquée)
                    if x.id.len() != 11 {
                        return only_sb || !(x.id.starts_with("UC") && !bch.is_empty() && bch.contains(&fold(&x.title)));
                    }
                    if only_sb {
                        return !full(x);
                    }
                    !blocked(x)
                        && !full(x)
                        && !(shorts && x.short)
                        && !(seen && x.pct >= 90)
                        && !(live && x.live)
                        && !(min > 0 && !x.live && !x.short && secs(&x.dur) > 0 && secs(&x.dur) < min)
                });
                r
            })
            .filter(|r| !r.items.is_empty())
            .collect()
    }

    /// Réglages reçus du serveur (autre TV du compte, restauration d'une sauvegarde) : appliqués comme si on les
    /// avait choisis ici, sans les renvoyer.
    pub(super) fn apply_prefs(&mut self, v: Vec<(String, String)>, t: u64, m: Option<String>) {
        self.syncing = true;
        let mut n = 0;
        for (k, x) in v {
            if PREF_LOCAL.contains(&k.as_str()) || self.prefs.get(&k) == Some(&x) {
                continue;
            }
            self.set_pref(&k, &x);
            n += 1;
        }
        self.syncing = false;
        let _ = std::fs::write(format!("{}/sync_ts.txt", self.c.files), t.to_string());
        if let Some(m) = m {
            self.toast(m);
        } else if n > 0 {
            crate::l!("réglages : {n} repris d'une autre TV du compte");
        }
    }

    pub(super) fn set_pref(&mut self, k: &str, v: &str) {
        self.prefs.insert(k.to_owned(), v.to_owned());
        remote_dirty();
        // synchronisation entre les TV du compte (sauf réglages propres à cette TV)
        if !self.syncing && !self.guest() && !PREF_LOCAL.contains(&k) && self.pref("sync") != "0" {
            push_prefs(&self.c, &self.prefs);
        }
        if k == "sync" && v == "1" && !self.syncing {
            pull_prefs(&self.c, true);
        }
        let s: String = self.prefs.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        if k == "ryd" {
            RYD.store(v == "1", std::sync::atomic::Ordering::Relaxed);
        }
        if k == "dns" {
            net::set_dns(v);
        }
        // filtres : les listes déjà chargées sont refaites depuis les copies sur disque (sans attendre le serveur)
        if k.starts_with("f_") {
            self.pcache.clear();
            self.stabs.clear();
            let f = self.c.files.clone();
            if let Ok(t) = std::fs::read_to_string(format!("{f}/home.txt")) {
                send(Ev::Home(super::parse_home(&t), false));
            }
            if let Ok(t) = std::fs::read_to_string(format!("{f}/feed.txt")) {
                send(Ev::Subs(super::parse_subs(&t), false));
            }
            if let Ok(t) = std::fs::read_to_string(format!("{f}/subspage.txt")) {
                send(Ev::SubsPage(parse_subs_page(&t)));
            }
        }
        if k == "cast" || k == "dial" {
            crate::cast::set_flags(self.pref("cast") == "1", self.pref("dial") == "1");
        }
        if k.starts_with("dearrow") {
            // titres et miniatures redemandés au serveur avec le nouveau réglage
            net::set_da(((self.pref("dearrow_t") == "1") as u8) | (((self.pref("dearrow_i") == "1") as u8) << 1));
            self.flush_tex = true;
            let bg = super::BOOT_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            super::spawn_boot(self.c.clone(), bg);
        }
        let _ = std::fs::write(format!("{}/settings.txt", self.c.files), s);
        if k == "quality" || k == "codec" || k == "hdr" {
            // les adresses déjà résolues ne correspondent plus aux nouvelles capacités
            self.res.clear();
            self.asked.clear();
            self.prepared = None;
        }
    }

    /// Page « Mise à jour » (comme SmartTube Beta) : bouton, puis les notes de version.
    pub(super) fn open_update(&mut self) {
        self.tab = 6;
        self.rail = false;
        self.upd_sel = 0;
        self.upd_scroll = false;
        self.upd_line = 0;
        if self.changelog.is_none() {
            fetch_changelog(&self.c);
        }
    }

    pub(super) fn key_update(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        // défilement des notes : Haut / Bas, OK ou Retour pour en sortir (pas de menu)
        if self.upd_scroll {
            match k {
                19 => self.upd_line = self.upd_line.saturating_sub(3),
                20 => self.upd_line += 3, // borné au dessin
                4 | 111 => self.upd_scroll = false,
                _ if ok => self.upd_scroll = false,
                _ => {}
            }
            return true;
        }
        match (self.upd_sel, k) {
            (_, 21) | (_, 4 | 111) => {
                self.rail = true;
                self.rail_acct = false;
                self.ri = super::R_UPD;
            }
            (0, 20) if self.changelog.as_ref().is_some_and(|c| !c.split_once('\u{1}').map_or(c.as_str(), |x| x.1).trim().is_empty()) => self.upd_sel = 1,
            (1, 19) => self.upd_sel = 0,
            (1, _) if ok => self.upd_scroll = true,
            (0, _) if ok => {
                if let Some((path, name)) = self.update.clone() {
                    crate::l!("installation de la mise à jour {name}");
                    self.toast(format!("Mise à jour {name} : confirmez l'installation"));
                    std::thread::spawn(move || crate::jv::inst(&path));
                } else if !self.upd_busy {
                    self.upd_busy = true;
                    check_now(&self.c);
                }
            }
            _ => {}
        }
        true
    }

    /// Page « Mise à jour » : en-tête centré (grande icône, état et version, bouton), puis les notes de version dans
    /// une fenêtre façon éditeur de code (barre de titre, intertitres, puces colorées, police à chasse fixe) avec une
    /// barre de défilement discrète.
    pub(super) fn draw_update(&mut self, gl: &mut Gl, sx: f32) {
        const BGC: Rgba = [0.059, 0.059, 0.059, 1.0];
        const ACC: Rgba = [1.0, 0.33, 0.33, 1.0];
        const DIMT: Rgba = [0.62, 0.62, 0.62, 1.0];
        let x0 = 172.0 + sx;
        let (xl, xr) = (x0, 1830.0);
        let cx = (xl + xr) / 2.0;
        gl.rect(0.0, 0.0, 1920.0, 170.0, BGC);
        gl.text("Mise à jour", x0, 119.0, 45, 2, FOC, 900.0);
        let mine = option_env!("UT_VN").unwrap_or(env!("CARGO_PKG_VERSION"));
        let center = |gl: &mut Gl, t: &str, y: f32, px: u16, f: u8, c: Rgba| {
            let w = gl.measure(t, px, f);
            gl.text(t, cx - w / 2.0, y, px, f, c, 1600.0);
        };
        // grande icône, pastille rouge si une version est prête
        let avail = self.update.is_some();
        gl.circle(cx, 236.0, 66.0, [0.16, 0.16, 0.16, 1.0]);
        gl.icon(ic::SYSTEM_UPDATE, cx, 236.0, 72, avail, FOC);
        if avail {
            gl.circle(cx + 46.0, 190.0, 13.0, BGC);
            gl.circle(cx + 46.0, 190.0, 10.0, [1.0, 0.13, 0.13, 1.0]);
        }
        // état · version
        let line = match &self.update {
            Some((_, n)) => format!("Mise à jour disponible  ·  v{n}"),
            None => format!("Aucune mise à jour  ·  Actuelle : v{mine}"),
        };
        center(gl, &line, 352.0, 32, 2, FOC);
        if avail {
            center(gl, &format!("Actuelle : v{mine}"), 392.0, 24, 0, DIMT);
        }
        // bouton centré
        let foc_b = self.upd_sel == 0 && !self.rail;
        let label = if avail {
            "Installer la mise à jour"
        } else if self.upd_busy {
            "Recherche en cours…"
        } else {
            "Rechercher une mise à jour"
        };
        let bw = gl.measure(label, 30, 1) + 124.0;
        let by = if avail { 424.0 } else { 400.0 };
        let bx = cx - bw / 2.0;
        gl.rrect(bx, by, bw, 76.0, 38.0, if foc_b { FOC } else { [0.2, 0.2, 0.2, 1.0] });
        let c = if foc_b { BLACK } else { FOC };
        gl.icon(if avail { ic::SYSTEM_UPDATE } else { ic::REFRESH }, bx + 48.0, by + 38.0, 34, false, c);
        gl.text(label, bx + 84.0, by + 49.0, 30, 1, c, bw);

        // fenêtre des notes de version
        let (wx, wy, ww) = (xl, by + 120.0, xr - xl);
        let wh = 1040.0 - wy;
        let foc_blk = self.upd_sel == 1 && !self.upd_scroll && !self.rail;
        if foc_blk {
            gl.ring(wx - 9.0, wy - 9.0, ww + 18.0, wh + 18.0, 27.0, 9.0, FOC);
        }
        gl.rrect(wx, wy, ww, wh, 18.0, [0.075, 0.078, 0.09, 1.0]);
        // barre de titre : trois pastilles, nom du fichier
        let bar = 52.0;
        gl.rrect(wx, wy, ww, bar, 18.0, [0.12, 0.125, 0.14, 1.0]);
        gl.rect(wx, wy + bar - 18.0, ww, 18.0, [0.12, 0.125, 0.14, 1.0]);
        gl.rect(wx, wy + bar, ww, 1.0, [1.0, 1.0, 1.0, 0.06]);
        for (k, col) in [[1.0, 0.37, 0.34, 1.0], [1.0, 0.74, 0.18, 1.0], [0.16, 0.79, 0.25, 1.0]].iter().enumerate() {
            gl.circle(wx + 30.0 + 26.0 * k as f32, wy + bar / 2.0, 7.5, *col);
        }
        // version à laquelle appartiennent les notes (dernière publiée)
        let nv = self.update.as_ref().map(|u| u.1.clone()).or_else(|| self.changelog.as_ref().and_then(|c| c.split_once('\u{1}').map(|x| x.0.to_owned()))).filter(|v| !v.is_empty()).unwrap_or_else(|| mine.to_owned());
        let title = format!("notes-de-version — v{nv}.txt");
        let tw = gl.measure(&title, 20, 5);
        gl.text(&title, wx + ww / 2.0 - tw / 2.0, wy + bar / 2.0 + 7.0, 20, 5, DIMT, ww);

        let text = match self.changelog.as_ref().map(|c| c.split_once('\u{1}').map_or(c.as_str(), |x| x.1)) {
            None => String::new(),
            Some(t) if t.trim().is_empty() => "Pas de notes pour cette version.".to_owned(),
            Some(t) => t.to_owned(),
        };
        // lignes : intertitre (0), puce (1), suite d'une puce (2), texte (3), vide (4)
        let (px, lh, pad) = (24u16, 36.0, 34.0);
        let tx = wx + pad;
        let maxw = ww - 2.0 * pad - 40.0;
        let mut lines: Vec<(u8, String)> = Vec::new();
        let mut in_bullet = false;
        for raw in text.lines() {
            let l = raw.trim_end();
            if l.trim().is_empty() {
                lines.push((4, String::new()));
                in_bullet = false;
                continue;
            }
            let (kind, body) = if let Some(b) = l.trim_start().strip_prefix("- ").or_else(|| l.trim_start().strip_prefix("* ")) {
                in_bullet = true;
                (1u8, b.to_owned())
            } else if in_bullet && l.starts_with(' ') {
                (2, l.trim().to_owned())
            } else if !l.starts_with(' ') && l.chars().count() < 40 && !l.ends_with('.') {
                in_bullet = false;
                (0, l.to_owned())
            } else {
                (3, l.trim().to_owned())
            };
            if kind == 0 {
                lines.push((0, body));
                continue;
            }
            // coupe à la largeur (après la puce)
            let indent = if kind == 3 { 0.0 } else { 34.0 };
            let mut cur = String::new();
            let mut first = kind != 2;
            for w in body.split(' ') {
                let cand = if cur.is_empty() { w.to_owned() } else { format!("{cur} {w}") };
                if !cur.is_empty() && gl.measure(&cand, px, 5) > maxw - indent {
                    lines.push((if first && kind == 1 { 1 } else if kind == 3 { 3 } else { 2 }, std::mem::take(&mut cur)));
                    first = false;
                    cur = w.to_owned();
                } else {
                    cur = cand;
                }
            }
            lines.push((if first && kind == 1 { 1 } else if kind == 3 { 3 } else { 2 }, cur));
        }
        let top = wy + bar + 18.0;
        let vis = ((wy + wh - 18.0 - top) / lh) as usize;
        let max_first = lines.len().saturating_sub(vis);
        if self.upd_line > max_first {
            self.upd_line = max_first;
        }
        for (i, (kind, l)) in lines.iter().skip(self.upd_line).take(vis).enumerate() {
            let y = top + 26.0 + lh * i as f32;
            match kind {
                0 => {
                    gl.text(l, tx, y + 2.0, 26, 2, FOC, maxw);
                    gl.rrect(tx, y + 12.0, 36.0, 4.0, 2.0, ACC);
                }
                1 => {
                    // puce : petit triangle de la couleur d'accent
                    gl.tri((tx + 8.0, y - 15.0), (tx + 8.0, y - 1.0), (tx + 20.0, y - 8.0), ACC);
                    gl.text(l, tx + 34.0, y, px, 5, [0.88, 0.9, 0.88, 1.0], maxw);
                }
                2 => {
                    gl.text(l, tx + 34.0, y, px, 5, [0.88, 0.9, 0.88, 1.0], maxw);
                }
                3 => {
                    gl.text(l, tx, y, px, 5, [0.88, 0.9, 0.88, 1.0], maxw);
                }
                _ => {}
            }
        }
        // barre de défilement : discrète (grise, fine), blanche et plus épaisse pendant le défilement
        if lines.len() > vis {
            let (sxx, sy, sh) = (wx + ww - 22.0, top + 6.0, wy + wh - 18.0 - top - 12.0);
            gl.rrect(sxx - 1.0, sy, 4.0, sh, 2.0, [1.0, 1.0, 1.0, 0.07]);
            let kh = (sh * vis as f32 / lines.len() as f32).max(40.0);
            let ky = sy + (sh - kh) * self.upd_line as f32 / max_first.max(1) as f32;
            if self.upd_scroll {
                gl.rrect(sxx - 4.0, ky, 10.0, kh, 5.0, FOC);
            } else {
                gl.rrect(sxx - 1.0, ky, 4.0, kh, 2.0, [0.5, 0.5, 0.5, 1.0]);
            }
        }
        // menu, messages et affichage : faits par la page commune (comme les Paramètres)
    }

    pub(super) fn open_settings(&mut self) {
        self.tab = 5;
        self.rail = false;
        self.set_in = false;
        self.set_confirm = false;
        self.set_lv = false;
        if !matches!(SETTINGS.get(self.set_c), Some(SetE::Cat { .. })) {
            self.set_c = 0;
        }
    }

    fn set_opts(&self) -> usize {
        match &SETTINGS[self.set_i] {
            SetE::Choice { opts, .. } => opts.len(),
            SetE::Action { id: 11, .. } => 1 + self.def_accs().len(),
            SetE::Action { .. } | SetE::Sections | SetE::Sponsor | SetE::Admin | SetE::Block | SetE::SbFull | SetE::Look { .. } => 1,
            _ => 0,
        }
    }

    /// Écran « Lier votre compte YouTube », sur le modèle de l'écran de connexion de l'appli TV (capture de
    /// l'utilisateur, mesures ×1,07) : à gauche titre, description et un seul bouton (nouveau code) ; à droite le QR
    /// code (points ronds, repères arrondis, centre libre pour le logo) sur une carte blanche, l'adresse et le code.
    pub(super) fn draw_link_scr(&self, gl: &mut Gl) {
        let st = match (&self.web_cookie, &self.web_name) {
            (Some(_), Some(n)) if !self.link_step => format!("Session actuelle : {n}"),
            _ => "Aucune session liée : historique non envoyé".to_owned(),
        };
        let (u, code) = self.web_link.clone().unwrap_or_default();
        let host = u.lines().next().unwrap_or("").trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/').to_owned();
        let cd = if code.len() == 6 { format!("{}-{}", &code[..3], &code[3..]) } else { String::new() };
        self.draw_pair(
            gl,
            Pair {
                step: if self.link_step { "Étape 2 sur 2" } else { "" },
                title: "Lier votre compte YouTube",
                desc: "Les vidéos regardées sur cette TV iront dans l'historique de votre compte YouTube, et reprendront au même endroit sur vos autres appareils.",
                status: &st,
                foot: if self.link_step { "Plus tard : Paramètres → Lier la session web" } else { "" },
                qr: self.web_qr.as_ref(),
                host: &host,
                code: &cd,
                google: false,
            },
        );
    }

    /// Écran d'appairage sur le modèle de l'écran de connexion de l'appli TV (capture de l'utilisateur, mesures
    /// ×1,07) : à gauche l'étape, le titre, la description et un seul bouton (nouveau code) ; à droite le QR code
    /// (points ronds, repères arrondis, centre libre pour le logo) sur une carte blanche, l'adresse et le code.
    pub(super) fn draw_pair(&self, gl: &mut Gl, p: Pair) {
        // fond de l'écran de connexion de l'appli TV (uni_tube_gradient_1280x720), dégradé en attendant
        match self.avatars.get(LINK_BG) {
            Some(&t) => gl.rimage(t, 0.0, 0.0, gl.w, gl.h, 0.0, 1.0),
            None => gl.hgrad(0.0, 0.0, gl.w, gl.h, [0.063, 0.063, 0.063, 1.0], [0.17, 0.02, 0.2, 1.0]),
        }
        const SOFT: Rgba = [1.0, 0.9, 0.86, 1.0];
        let lt = self.logo(gl, true);
        gl.image_rgba(lt, 144.0, 100.0, 195.0, 64.0, 1.0);
        if !p.step.is_empty() {
            gl.text(p.step, 144.0, 206.0, 26, 1, [0.8, 0.8, 0.8, 1.0], 700.0);
        }
        let tl = gl.text_wrap(p.title, 144.0, 280.0, 72.0, 58, 2, WHITE, 700.0, 2).max(1);
        let dy = 280.0 + 72.0 * (tl as f32 - 1.0) + 70.0;
        gl.text_wrap(p.desc, 144.0, dy, 42.0, 30, 0, [0.92, 0.92, 0.92, 1.0], 650.0, 4);
        // un seul bouton, sélectionné
        let by = 620.0;
        gl.rrect(144.0, by, 647.0, 90.0, 14.0, [0.95, 0.95, 0.95, 1.0]);
        gl.icon(ic::REFRESH, 194.0, by + 45.0, 36, false, BLACK);
        gl.text("Générer un nouveau code", 240.0, by + 57.0, 31, 1, BLACK, 540.0);
        if !p.status.is_empty() {
            gl.text(p.status, 144.0, by + 150.0, 26, 0, [0.75, 0.75, 0.75, 1.0], 650.0);
        }
        if !p.foot.is_empty() {
            gl.text(p.foot, 144.0, 980.0, 26, 0, [0.75, 0.75, 0.75, 1.0], 700.0);
        }
        // carte du QR code
        let (qx, qy, qw) = (1086.0, 155.0, 538.0);
        gl.rrect(qx, qy, qw, qw, 36.0, WHITE);
        if let Some((n, m)) = p.qr {
            let n = *n;
            let pad = 22.0;
            let ms = (qw - 2.0 * pad) / n as f32;
            let (ox, oy) = (qx + pad, qy + pad);
            const K: Rgba = [0.0, 0.0, 0.0, 1.0];
            // centre libre pour le logo (≈ 23 % du côté, sur des modules entiers)
            let c = ((n as f32 * 0.23).round() as usize) | 1;
            let c0 = (n - c) / 2;
            let finder = |x: usize, y: usize| (x < 7 || x >= n - 7) && y < 7 || x < 7 && y >= n - 7;
            for y in 0..n {
                for x in 0..n {
                    if !m[y * n + x] || finder(x, y) || (x >= c0 && x < c0 + c && y >= c0 && y < c0 + c) {
                        continue;
                    }
                    gl.circle(ox + (x as f32 + 0.5) * ms, oy + (y as f32 + 0.5) * ms, ms * 0.44, K);
                }
            }
            // logo d'Ultimate Smart Tube (ou de Google à l'étape 1) dans le centre laissé libre (marge d'un demi-module)
            let lt = if p.google { self.logo_google(gl) } else { self.logo(gl, false) };
            let (lx, lw) = (c0 as f32 * ms + 0.5 * ms, (c as f32 - 1.0) * ms);
            gl.image_rgba(lt, ox + lx, oy + lx, lw, lw, 1.0);
            // repères : anneau arrondi épais et carré arrondi au centre
            for (fx, fy) in [(0, 0), (n - 7, 0), (0, n - 7)] {
                let (x, y) = (ox + fx as f32 * ms, oy + fy as f32 * ms);
                gl.rrect(x, y, 7.0 * ms, 7.0 * ms, 2.3 * ms, K);
                gl.rrect(x + ms, y + ms, 5.0 * ms, 5.0 * ms, 1.5 * ms, WHITE);
                gl.rrect(x + 2.0 * ms, y + 2.0 * ms, 3.0 * ms, 3.0 * ms, 0.9 * ms, K);
            }
        } else {
            let w = gl.measure("…", 60, 1);
            gl.text("…", qx + (qw - w) / 2.0, qy + qw / 2.0, 60, 1, [0.5, 0.5, 0.5, 1.0], qw);
        }
        // adresse et code
        let cx = qx + qw / 2.0;
        let center = |gl: &mut Gl, t: &str, y: f32, px: u16, f: u8, c: Rgba| {
            let w = gl.measure(t, px, f);
            gl.text(t, cx - w / 2.0, y, px, f, c, 900.0);
        };
        center(gl, "Scannez le QR code ou accédez à", 762.0, 28, 0, SOFT);
        center(gl, if p.host.is_empty() { "…" } else { p.host }, 818.0, 42, 2, WHITE);
        center(gl, "Saisissez le code", 885.0, 28, 0, SOFT);
        center(gl, if p.code.is_empty() { "…" } else { p.code }, 948.0, 52, 2, WHITE);
        // messages (connexion refusée, session déjà liée…)
        self.draw_toast(gl, 880.0);
        gl.present([0.0; 4]);
    }

    /// Compte tout juste ajouté : étape 2, liaison de la session web (fermée toute seule si elle l'est déjà).
    pub(super) fn after_login(&mut self) {
        self.link_scr = true;
        self.link_step = true;
        self.web_link = None;
        self.web_qr = None;
        self.want_banner(LINK_BG);
        web_code(&self.c);
        web_check(&self.c);
    }

    /// Oublie la session web (serveur et TV), après confirmation.
    fn web_forget(&mut self) {
        let c = self.c.clone();
        thread::spawn(move || {
            let _ = q(&c, "/v1/web/forget?x=1");
        });
        let _ = std::fs::remove_file(format!("{}/webname.txt", self.c.files));
        self.web_cookie = None;
        self.web_name = None;
        self.web_link = None;
        self.toast("Session web oubliée");
        self.set_in = false;
    }

    /// Touches des Paramètres : liste à gauche, choix à droite (OK applique).
    pub(super) fn key_settings(&mut self, k: i32) -> bool {
        if self.sed.is_some() {
            return self.key_sed(k);
        }
        let ok = matches!(k, 23 | 66 | 96);
        // écran de liaison : OK génère un nouveau code (et QR code), Retour le ferme
        if self.link_scr {
            if ok {
                self.web_link = None;
                self.web_qr = None;
                web_code(&self.c);
            } else if matches!(k, 4 | 111) {
                self.link_scr = false;
                self.link_step = false;
                self.web_link = None;
                self.web_qr = None;
            }
            return true;
        }
        // confirmation : déconnexion ou oubli de la session web (selon l'entrée choisie)
        if self.set_confirm {
            self.set_confirm = false;
            if ok {
                if matches!(SETTINGS[self.set_i], SetE::Action { id: 7, .. }) {
                    self.web_forget();
                } else {
                    self.logout();
                }
            }
            return true;
        }
        if self.set_in && matches!(SETTINGS[self.set_i], SetE::Sections) {
            return self.key_sections(k);
        }
        if self.set_in && matches!(SETTINGS[self.set_i], SetE::Sponsor) {
            return self.key_sponsor(k);
        }
        if self.set_in && matches!(SETTINGS[self.set_i], SetE::Admin) {
            return self.key_admin(k);
        }
        if self.set_in && matches!(SETTINGS[self.set_i], SetE::Block) {
            return self.key_block(k);
        }
        if self.set_in && matches!(SETTINGS[self.set_i], SetE::SbFull) {
            return self.key_sbfull(k);
        }
        if let (true, SetE::Look { id, .. }) = (self.set_in, &SETTINGS[self.set_i]) {
            return self.key_look(*id, k);
        }
        if self.set_in {
            let n = self.set_opts();
            match k {
                4 | 111 | 21 => self.set_in = false,
                19 => self.set_o = self.set_o.saturating_sub(1),
                20 => self.set_o = (self.set_o + 1).min(n.saturating_sub(1)),
                _ if ok => match &SETTINGS[self.set_i] {
                    SetE::Choice { key, opts, .. } => {
                        let (key, v) = (*key, opts[self.set_o].1);
                        self.set_pref(key, v);
                    }
                    SetE::Action { id: 1, .. } => self.set_confirm = true,
                    SetE::Action { id: 11, .. } => {
                        let d = if self.set_o == 0 { String::new() } else { self.def_accs().get(self.set_o - 1).map_or(String::new(), |a| a.0.clone()) };
                        super::set_default_profile(&self.c, &d);
                        self.def_on = super::default_profile(&self.c).is_some();
                    }
                    SetE::Action { id: 6, .. } => {
                        self.web_link = None;
                        self.web_qr = None;
                        self.link_scr = true;
                        self.want_banner(LINK_BG);
                        web_code(&self.c);
                    }
                    SetE::Action { id: 7, .. } => self.set_confirm = true,
                    SetE::Action { id: 8, .. } => {
                        self.sed = Some(SrvEd::new(&self.srv_text(), false));
                        self.set_in = false;
                    }
                    SetE::Action { id: 4, .. } => {
                        if self.pref("cast") != "1" {
                            self.toast("Activez d'abord le cast");
                        } else {
                            self.cast_code = None;
                            crate::cast::code();
                        }
                    }
                    SetE::Action { id: 5, .. } => {
                        self.cast_code = None;
                        crate::cast::forget();
                        self.set_in = false;
                    }
                    SetE::Action { id: 3, .. } => {
                        self.set_in = false;
                        self.acct_anim = Some(Instant::now());
                        self.open_picker(false);
                    }
                    SetE::Action { id: 9, .. } => {
                        let (c, body) = (self.c.clone(), sync_body(&self.prefs));
                        thread::spawn(move || match net::http_post(&c.srv, &format!("/v1/prefs/backup?dev={}", c.dev), &body) {
                            Ok(s) => send(Ev::Msg(s.lines().find_map(|l| l.strip_prefix("m ")).unwrap_or("Réglages sauvegardés").to_owned())),
                            Err(e) => send(Ev::Msg(format!("Sauvegarde impossible : {e}"))),
                        });
                        self.set_in = false;
                    }
                    SetE::Action { id: 10, .. } => {
                        let c = self.c.clone();
                        thread::spawn(move || match q(&c, "/v1/prefs/restore?x=1") {
                            Ok(s) => {
                                let (t, v) = parse_prefs(&s);
                                let b: i64 = s.lines().find_map(|l| l.strip_prefix("b ")).and_then(|b| b.trim().parse().ok()).unwrap_or(0);
                                send(Ev::Prefs(c.dev.clone(), v, t, Some(format!("Réglages restaurés (sauvegarde {})", super::age(b)))));
                            }
                            Err(e) => send(Ev::Msg(format!("Restauration impossible : {e}"))),
                        });
                        self.set_in = false;
                    }
                    SetE::Action { id: 2, .. } => {
                        self.pos.clear();
                        self.pos_loaded = true;
                        let _ = std::fs::remove_file(format!("{}/pos.txt", self.c.files));
                        self.toast("Positions de reprise effacées");
                        self.set_in = false;
                    }
                    _ => {}
                },
                _ => {}
            }
            return true;
        }
        // barre « Rechercher dans les paramètres » : OK ouvre la recherche (choisir un réglage y ramène)
        if self.set_bar && !self.set_lv {
            match k {
                20 => self.set_bar = false,
                21 if !self.set_mic => self.set_mic = true,
                22 => self.set_mic = false,
                21 | 4 | 111 => {
                    self.set_bar = false;
                    self.rail = true;
                    self.ri = super::R_SET;
                }
                _ if ok => {
                    let mic = self.set_mic;
                    self.set_bar = false;
                    self.search_back = Some((self.tab, self.r, self.cols.clone()));
                    self.open_search();
                    self.sscope = "set";
                    self.sq.clear();
                    self.sres.clear();
                    self.ssug.clear();
                    if mic {
                        self.start_voice();
                    }
                }
                _ => {}
            }
            return true;
        }
        // liste des catégories : haut/bas, OK ou droite y entre (sur sa première entrée, ou la dernière visitée)
        if !self.set_lv {
            let cats = set_cats();
            let p = cats.iter().position(|&c| c == self.set_c).unwrap_or(0);
            match k {
                19 if p == 0 => {
                    self.set_bar = true;
                    self.set_mic = true;
                }
                4 | 111 | 21 => {
                    self.rail = true;
                    self.ri = super::R_SET;
                }
                19 => self.set_c = cats[p.saturating_sub(1)],
                20 => self.set_c = cats[(p + 1).min(cats.len() - 1)],
                _ if ok || k == 22 => {
                    let (a, b) = cat_range(self.set_c);
                    if !(a..b).contains(&self.set_i) {
                        self.set_i = a;
                    }
                    self.set_lv = true;
                }
                _ => {}
            }
            return true;
        }
        match k {
            // retour aux catégories
            4 | 111 | 21 => self.set_lv = false,
            19 | 20 => {
                let (a, b) = cat_range(self.set_c);
                self.set_i = if k == 19 { self.set_i.saturating_sub(1).max(a) } else { (self.set_i + 1).min(b - 1) };
            }
            // Serveur : l'éditeur s'ouvre directement
            _ if (ok || k == 22) && matches!(SETTINGS[self.set_i], SetE::Action { id: 8, .. }) => {
                self.sed = Some(SrvEd::new(&self.srv_text(), false));
            }
            _ if ok || k == 22 => {
                if matches!(SETTINGS[self.set_i], SetE::Admin) {
                    self.adm.st = 1;
                    self.adm.pop = false;
                    self.adm.conf = false;
                    fetch_admin(&self.c);
                }
                if self.set_opts() > 0 {
                    self.set_in = true;
                    self.sec = (0, 0, false);
                    self.look = Default::default();
                    // focus sur la valeur actuelle
                    self.set_o = match &SETTINGS[self.set_i] {
                        SetE::Choice { key, opts, .. } => opts.iter().position(|o| o.1 == self.pref(key)).unwrap_or(0),
                        SetE::Action { id: 11, .. } => self.def_sel(),
                        _ => 0,
                    };
                }
            }
            _ => {}
        }
        true
    }

    /// Déconnexion du compte courant : le serveur l'oublie, ses caches sont effacés ; on passe au compte suivant
    /// (ou à l'écran de code s'il n'en reste aucun).
    fn logout(&mut self) {
        let c = self.c.clone();
        let _ = net::http(&c.srv, &format!("/v1/logout?dev={}", c.dev));
        for f in ["home.txt", "feed.txt", "subspage.txt", "me.txt", "pos.txt", "search.txt"] {
            let _ = std::fs::remove_file(format!("{}/{f}", c.files));
        }
        if c.dev != c.dev0 {
            let _ = std::fs::remove_dir_all(&c.files);
        }
        let mut v = super::profiles(&c);
        v.retain(|d| *d != c.dev);
        if v.is_empty() {
            v.push(c.dev0.clone());
        }
        super::save_profiles(&c, &v);
        let next = v[0].clone();
        self.switch_profile(&next);
        if v.len() > 1 {
            self.open_picker(true);
        }
        self.toast("Compte déconnecté de cette TV");
    }

    /// Passe sur un autre compte : nouvel état, nouveau fil de démarrage ; les images déjà chargées restent.
    pub(super) fn switch_profile(&mut self, dev: &str) {
        if self.playing.is_some() {
            self.stop_playing();
        }
        let bg = super::BOOT_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let c = super::prof_cfg(&self.c, dev);
        let mut v = super::profiles(&c);
        v.retain(|d| d != dev);
        v.insert(0, dev.to_owned());
        super::save_profiles(&c, &v);
        super::set_current(&c, dev);
        remote_dirty();
        let mut n = super::new_st(c.clone());
        n.tex = std::mem::take(&mut self.tex);
        n.avatars = std::mem::take(&mut self.avatars);
        n.avatar_asked = std::mem::take(&mut self.avatar_asked);
        *self = n;
        crate::l!("compte : profil {dev}");
        super::spawn_boot(c, bg);
    }

    /// Nouveau compte : nouvel identifiant, écran de code ; Retour l'annule.
    fn add_account(&mut self) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1);
        let dev = format!("{:016x}", (t as u64) ^ 0x5bd1_e995_9e37_79b9);
        self.switch_profile(&dev);
    }

    /// Abandon de l'ajout d'un compte (écran de code) : retour au compte précédent.
    pub(super) fn cancel_add(&mut self) {
        let c = self.c.clone();
        let _ = std::fs::remove_file(format!("{}/unlock.txt", c.base));
        let mut v = super::profiles(&c);
        if super::prof_me(&c, &c.dev).is_none() && v.len() > 1 {
            v.retain(|d| *d != c.dev);
            super::save_profiles(&c, &v);
            if c.dev != c.dev0 {
                let _ = std::fs::remove_dir_all(&c.files);
            }
            let prev = super::previous_profile(&c).filter(|d| v.contains(d)).unwrap_or_else(|| v[0].clone());
            self.switch_profile(&prev);
            self.open_picker(true);
        }
    }

    /// Comptes connectés de la TV (sans l'invité) : (profil, chaîne, nom), pour « Compte par défaut ».
    fn def_accs(&self) -> Vec<(String, String, String)> {
        super::profiles(&self.c).into_iter().filter(|d| !d.starts_with('g')).filter_map(|d| super::prof_me(&self.c, &d).map(|(ch, n)| (d, ch, n))).collect()
    }

    /// Ligne cochée de « Compte par défaut » : 0 désactivé, sinon 1 + rang du compte.
    fn def_sel(&self) -> usize {
        let d = std::fs::read_to_string(format!("{}/default.txt", self.c.base)).unwrap_or_default();
        self.def_accs().iter().position(|a| a.0 == d.trim()).map_or(0, |i| i + 1)
    }

    /// Écran « Qui regarde ? » : comptes connectés de la TV, le dernier utilisé sélectionné.
    pub(super) fn open_picker(&mut self, start: bool) {
        let c = self.c.clone();
        let mut acc: Vec<(String, String, String)> = Vec::new();
        for d in super::profiles(&c).into_iter().filter(|d| !d.starts_with('g')) {
            match super::prof_me(&c, &d) {
                Some((ch, name)) => acc.push((d, ch, name)),
                // profil sans compte : seul le courant est gardé (connexion en cours)
                None if d == c.dev && !start => acc.push((d, String::new(), "Compte à connecter".into())),
                None => {}
            }
        }
        let sel = acc.iter().position(|a| a.0 == c.dev).unwrap_or(0);
        self.rail = false;
        self.pk_row = 0;
        self.pinfo.clear();
        self.picker = Some((acc, sel, start));
    }

    /// @identifiant, e-mail et verrou d'un profil (gardés jusqu'au prochain changement).
    pub(super) fn pinfo_of(&mut self, dev: &str) -> (String, String, bool) {
        if let Some(x) = self.pinfo.get(dev) {
            return x.clone();
        }
        let (h, e) = super::prof_info(&self.c, dev).map(|i| (i.2, i.3)).unwrap_or_default();
        let x = (h, e, super::prof_locked(&self.c, dev));
        self.pinfo.insert(dev.to_owned(), x.clone());
        x
    }

    /// Choix d'un compte : compte verrouillé -> son code d'abord (sauf le compte courant déjà déverrouillé).
    fn pick_account(&mut self, dev: &str) {
        let cur = dev == self.c.dev;
        if super::prof_locked(&self.c, dev) && !(cur && self.unlocked) {
            self.pin = Some(Pin::new(dev, PIN_UNLOCK));
            return;
        }
        self.picker = None;
        if !cur {
            self.switch_profile(dev);
            self.unlocked = true;
        }
    }

    pub(super) fn key_picker(&mut self, k: i32) -> bool {
        let start0 = self.picker.as_ref().is_some_and(|p| p.2);
        // roue du compte (sous le compte sélectionné) et « Regarder en tant qu'invité » (en bas)
        let (nacc, sel0) = self.picker.as_ref().map_or((0, 0), |p| (p.0.len(), p.1));
        let on_acc = sel0 < nacc;
        match (self.pk_row, k) {
            (0, 20) => {
                self.pk_row = if on_acc { 1 } else { 2 };
                return true;
            }
            (1, 19) | (2, 19) if self.pk_row == 1 || !on_acc => {
                self.pk_row = 0;
                return true;
            }
            (2, 19) => {
                self.pk_row = 1;
                return true;
            }
            (1, 20) => {
                self.pk_row = 2;
                return true;
            }
            (1, 23 | 66 | 96) => {
                let dev = self.picker.as_ref().map(|p| p.0[p.1].0.clone()).unwrap_or_default();
                self.acct_panel = Some((dev, 0, None));
                return true;
            }
            // gauche depuis « invité », ou depuis la roue du premier compte : menu de gauche (« Qui regarde ? » du menu)
            (2, 21) | (1, 21) if !start0 && (self.pk_row == 2 || sel0 == 0) => {
                self.pk_row = 0;
                self.picker = None;
                self.rail = true;
                self.rail_acct = true;
                return true;
            }
            (1, 21 | 22) => {
                // la roue suit le compte sélectionné (pas sur « Ajouter un compte »)
                if let Some(p) = self.picker.as_mut() {
                    p.1 = if k == 21 { p.1.saturating_sub(1) } else { (p.1 + 1).min(nacc.saturating_sub(1)) };
                }
                return true;
            }
            // « Regarder en tant qu'invité » : profil invité de cette TV (« g » + identifiant), sans compte Google
            (2, 23 | 66 | 96) => {
                let g = format!("g{}", self.c.dev0);
                match net::http(&self.c.srv, &format!("/v1/guest?dev={g}")) {
                    Ok(_) => {
                        self.picker = None;
                        self.pk_row = 0;
                        if self.c.dev != g {
                            self.switch_profile(&g);
                        }
                    }
                    Err(e) => self.toast(format!("Mode invité impossible : {e}")),
                }
                return true;
            }
            (2, 21 | 22) => return true,
            (1 | 2, 4 | 111) => {
                self.pk_row = 0;
                return true;
            }
            _ => {}
        }
        // écran de sortie : premier Retour = avertissement si « deux appuis pour quitter »
        if matches!(k, 4 | 111) && start0 && self.pref("exit2") == "1" && !self.back_armed() {
            self.back_at = Some(Instant::now());
            self.toast("Appuyez de nouveau sur Retour pour quitter l'application");
            return true;
        }
        let Some((acc, sel, start)) = self.picker.as_mut() else { return false };
        let n = acc.len() + 1; // + « Ajouter un compte »
        match k {
            21 | 4 | 111 if !*start && (*sel == 0 || matches!(k, 4 | 111)) => {
                self.picker = None;
                self.rail = true;
                self.rail_acct = true;
            }
            21 => *sel = sel.saturating_sub(1),
            22 => *sel = (*sel + 1).min(n - 1),
            23 | 66 | 96 => {
                if *sel == acc.len() {
                    self.picker = None;
                    // compte courant pas encore connecté (premier lancement) : son écran de code est déjà là
                    if super::prof_me(&self.c, &self.c.dev).is_some() {
                        self.add_account();
                    }
                } else {
                    let dev = acc[*sel].0.clone();
                    self.pick_account(&dev);
                }
            }
            _ => {}
        }
        true
    }

    /// « Qui regarde ? » depuis le menu (appli TV) : panneau dans la zone de contenu, menu replié à gauche
    /// (ou déplié, sans sélection, quand le compte est sélectionné dans le menu). Mesuré sur l'appli :
    /// titre centré à 205, avatars de 296 px tous les 360 px (premier centré à 336), nom à 668, @ à 712.
    pub(super) fn draw_picker_panel(&mut self, gl: &mut Gl) {
        let c = self.c.clone();
        let (acc, sel, active) = match self.picker.clone() {
            Some((a, s, _)) => (a, s, true),
            None => {
                let mut a: Vec<(String, String, String)> = Vec::new();
                for d in super::profiles(&c).into_iter().filter(|d| !d.starts_with('g')) {
                    if let Some((ch, name)) = super::prof_me(&c, &d) {
                        a.push((d, ch, name));
                    }
                }
                let s = a.iter().position(|x| x.0 == c.dev).unwrap_or(0);
                (a, s, false)
            }
        };
        let sx = self.arail.v * super::RAIL_SHIFT;
        let n = acc.len() + 1;
        // animation « pile de pièces » : la pile arrive de la gauche (P0), puis à chaque étape (P) la pile
        // moins sa pièce du dessous glisse d'une place : chaque compte sort de derrière le précédent
        const P0: f32 = 0.17;
        const P: f32 = 0.11;
        let e = self.acct_anim.map_or(10.0, |t| t.elapsed().as_secs_f32());
        let ease = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
        let s0 = ease(e / P0);
        let step_k = |k: usize| ease((e - P0 - (k as f32 - 1.0) * P) / P);
        let t = "Qui regarde ?";
        let tw = gl.measure(t, 56, 0);
        gl.alpha = s0;
        gl.text(t, 960.0 + sx * 0.5 - tw / 2.0, 226.0, 56, 0, FOC, 1200.0);
        gl.alpha = 1.0;
        let d = 296.0;
        // cadre de sélection (posé pendant l'arrivée des pièces, qui bougent)
        let sslot: f32 = (1..=sel).map(step_k).sum();
        let scx = 336.0 + sx - (1.0 - s0) * 300.0 + 360.0 * sslot - 360.0 * sel.saturating_sub(3) as f32;
        let gr = Self::guest_rect(gl, 960.0 + sx * 0.5, 924.0);
        let to = if !active {
            None
        } else {
            match self.pk_row {
                0 => Some([scx - d / 2.0 - 10.0, 460.0 - d / 2.0 - 10.0, d + 20.0, d + 20.0]),
                1 if sel < acc.len() => Some([scx - 36.0, 755.0, 72.0, 72.0]),
                2 => Some(gr),
                _ => None,
            }
        };
        let hl = self.pick_glide(2, to, e < P0 + P * n as f32 || sx.abs() > 0.5);
        // dessin de la dernière pièce à la première : la pièce du dessus (premier compte) reste devant
        for i in (0..n).rev() {
            let slot: f32 = (1..=i).map(step_k).sum();
            let cx = 336.0 + sx - (1.0 - s0) * 300.0 + 360.0 * slot - 360.0 * sel.saturating_sub(3) as f32;
            if cx > gl.w + d {
                continue;
            }
            // libellés : visibles une fois la pièce arrivée à sa place
            let lab = if i == 0 { s0 } else { step_k(i) };
            gl.alpha = 1.0;
            let foc = active && i == sel;
            let cy = 460.0;
            let dim = if foc || (!active && i == sel) { 1.0 } else { 0.55 };
            if i < acc.len() {
                let (_, ch, name) = &acc[i];
                if !ch.is_empty() {
                    self.want_avatar(ch);
                }
                // pièces opaques pendant l'empilement (sinon on verrait celles de dessous)
                if i > 0 && lab < 1.0 {
                    gl.circle(cx, cy, d / 2.0, super::BG);
                }
                // pièces opaques (elles sortent de derrière le menu, puis de derrière la précédente)
                gl.alpha = if lab < 1.0 { 1.0 } else { dim };
                self.avatar(gl, ch, name, cx - d / 2.0, cy - d / 2.0, d);
                let (handle, _, locked) = self.pinfo_of(&acc[i].0);
                if locked {
                    gl.icon(ic::LOCK, cx, cy + d / 2.0 - 40.0, 40, false, WHITE);
                }
                gl.alpha = lab;
                let col = if foc { FOC } else { [0.67, 0.67, 0.67, dim] };
                let nw = gl.measure(name, 36, 0).min(330.0);
                gl.text(name, cx - nw / 2.0, 668.0, 36, 0, col, 330.0);
                // compte sélectionné : @identifiant et roue de ses paramètres (appli TV ; masqués sur « invité »)
                if active && i == sel && self.pk_row != 2 && !handle.is_empty() {
                    let hw = gl.measure(&handle, 24, 0).min(330.0);
                    gl.text(&handle, cx - hw / 2.0, 710.0, 24, 0, [0.67, 0.67, 0.67, 1.0], 330.0);
                }
                if active && i == sel && self.pk_row != 2 {
                    let g = cover_k(hl, [cx - 36.0, 755.0, 72.0, 72.0]);
                    gl.circle(cx, 791.0, 36.0, super::mix([0.2, 0.2, 0.2, 1.0], FOC, g));
                    gl.icon(ic::SETTINGS, cx, 791.0, 38, false, super::mix(FOC, BLACK, g));
                }
                gl.alpha = 1.0;
            } else {
                gl.alpha = 1.0;
                gl.circle(cx, cy, d / 2.0, [0.17, 0.17, 0.17, 1.0]);
                gl.icon(ic::ADD, cx, cy, 120, false, if foc { FOC } else { [0.8, 0.8, 0.8, 1.0] });
                gl.alpha = lab;
                let l = "Ajouter un compte";
                let nw = gl.measure(l, 36, 0).min(330.0);
                gl.text(l, cx - nw / 2.0, 668.0, 36, 0, if foc { FOC } else { [0.8, 0.8, 0.8, 1.0] }, 330.0);
                gl.alpha = 1.0;
            }
        }
        if active {
            self.draw_guest_btn(gl, 960.0 + sx * 0.5, 924.0, cover_k(hl, gr));
        }
        let gear = (active && sel < acc.len() && self.pk_row != 2).then_some((scx, 791.0));
        self.pick_frame(gl, 2, hl, gear, active.then_some((960.0 + sx * 0.5, 924.0, gr)));
        self.draw_rail(gl);
        self.draw_acct_panel(gl);
        self.draw_toast(gl, 980.0);
        gl.present(super::BG);
    }

    /// « Qui regarde ? » du démarrage (appli TV, capture de l'utilisateur ×1,07) : logo en haut au centre, fond
    /// « who_tube_gradient » de l'appli, avatars de 296 px tous les 351 px, le sélectionné plus grand avec anneau,
    /// les autres atténués ; nom, @identifiant et roue sous le compte sélectionné ; « Regarder en tant qu'invité ».
    pub(super) fn draw_picker(&mut self, gl: &mut Gl) {
        let Some((acc, sel, _)) = self.picker.clone() else { return };
        self.want_banner(WHO_BG);
        match self.avatars.get(WHO_BG) {
            Some(&t) => gl.rimage(t, 0.0, 0.0, gl.w, gl.h, 0.0, 1.0),
            None => gl.grad(0.0, 0.0, gl.w, gl.h, [0.07, 0.06, 0.07, 1.0], [0.16, 0.06, 0.12, 1.0]),
        }
        let lt = self.logo(gl, true);
        gl.image_rgba(lt, 960.0 - 97.5, 132.0, 195.0, 64.0, 1.0);
        let n = acc.len() + 1;
        let step = 351.0;
        let first = 250.0 - step * sel.saturating_sub(4) as f32;
        let cy = 503.0;
        let scx = first + step * sel as f32;
        let gr = Self::guest_rect(gl, 960.0, 948.0);
        let to = match self.pk_row {
            0 => Some([scx - 172.0, cy - 172.0, 344.0, 344.0]),
            1 if sel < acc.len() => Some([scx - 36.0, 809.0, 72.0, 72.0]),
            2 => Some(gr),
            _ => None,
        };
        let hl = self.pick_glide(1, to, false);
        for i in 0..n {
            let cx = first + step * i as f32;
            let foc = i == sel;
            let d = if foc { 320.0 } else { 296.0 };
            let dim = if foc { 1.0 } else { 0.45 };
            if i < acc.len() {
                let (dev, ch, name) = acc[i].clone();
                if !ch.is_empty() {
                    self.want_avatar(&ch);
                }
                gl.alpha = dim;
                self.avatar(gl, &ch, &name, cx - d / 2.0, cy - d / 2.0, d);
                let (handle, _, locked) = self.pinfo_of(&dev);
                if locked {
                    gl.icon(ic::LOCK, cx, cy + d / 2.0 - 40.0, 40, false, WHITE);
                }
                let nw = gl.measure(&name, 34, 2).min(330.0);
                gl.text(&name, cx - nw / 2.0, 710.0, 34, 2, FOC, 330.0);
                gl.alpha = 1.0;
                if foc && self.pk_row != 2 {
                    if !handle.is_empty() {
                        let hw = gl.measure(&handle, 24, 0).min(330.0);
                        gl.text(&handle, cx - hw / 2.0, 752.0, 24, 0, [0.75, 0.75, 0.75, 1.0], 330.0);
                    }
                    let g = cover_k(hl, [cx - 36.0, 809.0, 72.0, 72.0]);
                    gl.circle(cx, 845.0, 36.0, super::mix([1.0, 1.0, 1.0, 0.12], FOC, g));
                    gl.icon(ic::SETTINGS, cx, 845.0, 38, false, super::mix(FOC, BLACK, g));
                }
            } else {
                gl.alpha = if foc { 1.0 } else { 0.8 };
                gl.circle(cx, cy, d / 2.0, [1.0, 1.0, 1.0, 0.1]);
                gl.icon(ic::ADD, cx, cy, 120, false, FOC);
                let l = "Ajouter un compte";
                let nw = gl.measure(l, 34, 2).min(320.0);
                gl.text(l, cx - nw / 2.0, 710.0, 34, 2, FOC, 320.0);
                gl.alpha = 1.0;
            }
        }
        self.draw_guest_btn(gl, 960.0, 948.0, cover_k(hl, gr));
        let gear = (sel < acc.len() && self.pk_row != 2).then_some((scx, 845.0));
        self.pick_frame(gl, 1, hl, gear, Some((960.0, 948.0, gr)));
        self.draw_acct_panel(gl);
        self.draw_toast(gl, 1010.0);
        gl.present([0.059, 0.059, 0.059, 1.0]);
    }

    /// « Regarder en tant qu'invité » (pastille en bas au centre).
    fn draw_guest_btn(&self, gl: &mut Gl, cx: f32, cy: f32, k: f32) {
        let l = "Regarder en tant qu'invité";
        let w = gl.measure(l, 26, 1) + 68.0;
        gl.rrect(cx - w / 2.0, cy - 36.0, w, 72.0, 36.0, super::mix([1.0, 1.0, 1.0, 0.1], FOC, k));
        gl.text(l, cx - w / 2.0 + 34.0, cy + 9.0, 26, 1, super::mix(FOC, BLACK, k), w);
    }

    /// Bouton « Regarder en tant qu'invité » centré sur (cx, cy) : rectangle.
    fn guest_rect(gl: &mut Gl, cx: f32, cy: f32) -> [f32; 4] {
        let w = gl.measure("Regarder en tant qu'invité", 26, 1) + 68.0;
        [cx - w / 2.0, cy - 36.0, w, 72.0]
    }

    /// « Qui regarde ? » : cadre de sélection qui glisse entre les comptes (anneau), la roue et le bouton invité
    /// (remplis en blanc à son passage). Renvoie le cadre affiché.
    fn pick_glide(&self, key: u64, to: Option<[f32; 4]>, snap: bool) -> Option<[f32; 4]> {
        // rangée des comptes ↔ boutons (roue, invité) : pas de glissement (clé différente : posé d'un coup) ;
        // d'un compte à l'autre et de la roue à l'invité : glissement
        let key = key * 2 + (self.pk_row != 0) as u64;
        match to {
            Some(t) => {
                if snap {
                    self.gpick.reset();
                    self.gpkr.reset();
                }
                Some(self.gpick.get(key, t))
            }
            None => {
                self.gpick.reset();
                self.gpkr.reset();
                None
            }
        }
    }

    /// « Qui regarde ? » : cadre par-dessus tout. Anneau autour d'un compte ; bloc plein sur la roue et le bouton
    /// invité, dont l'icône et le texte sont redessinés par-dessus.
    fn pick_frame(&self, gl: &mut Gl, key: u64, hl: Option<[f32; 4]>, gear: Option<(f32, f32)>, guest: Option<(f32, f32, [f32; 4])>) {
        let Some(h) = hl else { return };
        let key = key * 2 + (self.pk_row != 0) as u64;
        let fill = self.gpkr.get(key, [(self.pk_row != 0) as u8 as f32, 0.0, 0.0, 0.0])[0];
        if fill > 0.01 {
            let a = gl.alpha;
            gl.alpha = a * fill.min(1.0);
            gl.rrect(h[0], h[1], h[2], h[3], h[3].min(h[2]) / 2.0, FOC);
            gl.alpha = a;
            if let Some((x, y)) = gear {
                gl.icon(ic::SETTINGS, x, y, 38, false, super::mix(FOC, BLACK, cover_k(hl, [x - 36.0, y - 36.0, 72.0, 72.0])));
            }
            if let Some((cx, cy, gr)) = guest {
                let l = "Regarder en tant qu'invité";
                gl.text(l, gr[0] + 34.0, cy + 9.0, 26, 1, super::mix(FOC, BLACK, cover_k(hl, gr)), gr[2]);
                let _ = cx;
            }
        }
        gl.ring(h[0], h[1], h[2], h[3], h[3].min(h[2]) / 2.0, 9.0, FOC);
    }

    /// Paramètres d'un compte (roue) : panneau à droite comme l'appli TV : avatar, nom, e-mail, « Verrouillage du
    /// compte » (Activé / Désactivé) et « Supprimer le compte ».
    pub(super) fn draw_acct_panel(&mut self, gl: &mut Gl) {
        let Some((dev, sel, armed)) = self.acct_panel.clone() else { return };
        let (ch, name, _, email) = super::prof_info(&self.c, &dev).unwrap_or_default();
        let locked = super::prof_locked(&self.c, &dev);
        gl.alpha = 1.0;
        gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.6]);
        gl.rrect(1200.0, 36.0, 683.0, 1007.0, 36.0, [0.13, 0.13, 0.13, 1.0]);
        let cx = 1541.0;
        if !ch.is_empty() {
            self.want_avatar(&ch);
        }
        self.avatar(gl, &ch, &name, cx - 170.0, 72.0, 340.0);
        let nw = gl.measure(&name, 34, 2).min(620.0);
        gl.text(&name, cx - nw / 2.0, 472.0, 34, 2, FOC, 620.0);
        let ew = gl.measure(&email, 28, 0).min(620.0);
        gl.text(&email, cx - ew / 2.0, 529.0, 28, 0, [0.75, 0.75, 0.75, 1.0], 620.0);
        let items: [(u32, &str, &str); 2] = [
            (ic::LOCK_OPEN, "Verrouillage du compte", if locked { "Activé" } else { "Désactivé" }),
            (ic::LOGIN, if armed.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) { "OK de nouveau : supprimer" } else { "Supprimer le compte" }, ""),
        ];
        // sélection qui glisse entre les deux lignes
        for k in 0..items.len() {
            gl.rrect(1236.0, 576.0 + 109.0 * k as f32, 611.0, 96.0, 16.0, [0.2, 0.2, 0.2, 1.0]);
        }
        let hy = self.gconf.get(2, [0.0, 576.0 + 109.0 * sel.min(items.len() - 1) as f32, 0.0, 0.0])[1];
        gl.rrect(1236.0, hy, 611.0, 96.0, 16.0, FOC);
        for (k, (icon, t, sub)) in items.iter().enumerate() {
            let y = 576.0 + 109.0 * k as f32;
            let kk = (1.0 - (y - hy).abs() / 109.0).clamp(0.0, 1.0);
            let f = kk > 0.5;
            let c = super::mix(FOC, BLACK, kk);
            gl.icon(if k == 0 && locked { ic::LOCK } else { *icon }, 1286.0, y + 48.0, 34, false, c);
            if sub.is_empty() {
                gl.text(t, 1331.0, y + 59.0, 30, 1, c, 480.0);
            } else {
                gl.text(t, 1331.0, y + 44.0, 30, 1, c, 440.0);
                gl.text(sub, 1331.0, y + 77.0, 22, 0, if f { [0.3, 0.3, 0.3, 1.0] } else { TXT }, 440.0);
                gl.icon(ic::CHEVRON_RIGHT, 1806.0, y + 48.0, 34, false, c);
            }
        }
    }

    pub(super) fn key_acct_panel(&mut self, k: i32) -> bool {
        let Some((dev, sel, armed)) = self.acct_panel.clone() else { return false };
        match k {
            19 => self.acct_panel = Some((dev, 0, None)),
            20 => self.acct_panel = Some((dev, 1, None)),
            4 | 111 | 21 => self.acct_panel = None,
            23 | 66 | 96 if sel == 0 => {
                // verrou : le créer (code + confirmation), ou le retirer (code actuel d'abord)
                let mode = if super::prof_locked(&self.c, &dev) { PIN_DISABLE } else { PIN_CREATE };
                self.pin = Some(Pin::new(&dev, mode));
            }
            23 | 66 | 96 => {
                if armed.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                    self.acct_panel = None;
                    self.remove_account(&dev);
                } else {
                    self.acct_panel = Some((dev, 1, Some(Instant::now())));
                    self.toast("Appuyez de nouveau sur OK pour supprimer ce compte de la TV");
                }
            }
            _ => {}
        }
        true
    }

    /// Supprime un compte de la TV (le serveur oublie sa liaison, ses fichiers sont effacés).
    fn remove_account(&mut self, dev: &str) {
        if dev == self.c.dev {
            self.logout();
            return;
        }
        let c = self.c.clone();
        let _ = net::http(&c.srv, &format!("/v1/logout?dev={dev}"));
        let pc = super::prof_cfg(&c, dev);
        if dev != c.dev0 {
            let _ = std::fs::remove_dir_all(&pc.files);
        } else {
            for f in ["home.txt", "feed.txt", "subspage.txt", "me.txt", "pos.txt", "search.txt", "lock.txt"] {
                let _ = std::fs::remove_file(format!("{}/{f}", pc.files));
            }
        }
        let mut v = super::profiles(&c);
        v.retain(|d| d != dev);
        if v.is_empty() {
            v.push(c.dev0.clone());
        }
        super::save_profiles(&c, &v);
        let start = self.picker.as_ref().is_some_and(|p| p.2);
        self.open_picker(start);
        self.toast("Compte supprimé de cette TV");
    }

    /// Écran du code de verrouillage (appli TV, captures ×1,07) : logo, titre, texte, avatar + nom + e-mail à
    /// gauche ; 4 ronds et pavé 1-9, 0, effacer à droite. Chiffres de la télécommande acceptés.
    pub(super) fn draw_pin(&mut self, gl: &mut Gl) {
        let Some(p) = self.pin.clone() else { return };
        gl.alpha = 1.0;
        gl.grad(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 1.0], [0.2, 0.01, 0.03, 1.0]);
        gl.hgrad(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.55], [0.3, 0.02, 0.05, 0.25]);
        let (ch, name, _, email) = super::prof_info(&self.c, &p.dev).unwrap_or_default();
        let unlock = matches!(p.mode, PIN_UNLOCK | PIN_DISABLE);
        let (title, sub) = match p.mode {
            PIN_CREATE => ("Créez un code de verrouillage pour le compte", "Ce code sera nécessaire pour accéder à votre compte sur cet appareil"),
            PIN_CONFIRM => ("Tapez de nouveau le code pour confirmer", ""),
            _ => ("Saisissez votre code", "Code oublié : « Besoin d'aide ? » pour vous reconnecter"),
        };
        let x = 96.0;
        let lines = wrap(gl, title, 72, 2, 980.0, 2);
        let ty = if lines.len() > 1 { 420.0 } else { 438.0 };
        let lt = self.logo(gl, true);
        gl.image_rgba(lt, x, ty - 212.0, 195.0, 64.0, 1.0);
        for (i, l) in lines.iter().enumerate() {
            gl.text(l, x, ty + 108.0 * i as f32, 72, 2, FOC, 1000.0);
        }
        let mut y = ty + 108.0 * (lines.len() as f32 - 1.0) + 62.0;
        if !sub.is_empty() {
            let n = gl.text_wrap(sub, x, y, 42.0, if unlock { 24 } else { 28 }, 0, FOC, 840.0, 2);
            y += 42.0 * n as f32 + 20.0;
        } else {
            y += 20.0;
        }
        // compte
        let ay = y + 48.0;
        if !ch.is_empty() {
            self.want_avatar(&ch);
        }
        self.avatar(gl, &ch, &name, x, ay - 42.0, 84.0);
        gl.text(&name, x + 108.0, ay - 2.0, 32, 0, FOC, 700.0);
        gl.text(&email, x + 108.0, ay + 34.0, 22, 0, [0.75, 0.75, 0.75, 1.0], 700.0);
        // « Besoin d'aide ? » (saisie du code d'un compte verrouillé)
        if unlock {
            let by = ay + 115.0;
            let l = "Besoin d'aide ?";
            let w = gl.measure(l, 30, 1) + 72.0;
            gl.rrect(x, by - 36.0, w, 72.0, 36.0, if p.left && !p.help { FOC } else { [1.0, 1.0, 1.0, 0.1] });
            gl.text(l, x + 36.0, by + 11.0, 30, 1, if p.left && !p.help { BLACK } else { FOC }, w);
        }
        // 4 ronds
        for i in 0..4 {
            let cx = 1338.0 + 55.6 * i as f32;
            if i < p.dig.len() {
                gl.circle(cx, 256.0, 13.0, FOC);
            } else {
                gl.ring(cx - 13.0, 243.0, 26.0, 26.0, 13.0, 2.0, FOC);
            }
        }
        // pavé
        for k in 0..11 {
            let (cx, cy) = pin_key_pos(k);
            let f = !p.left && !p.help && p.sel == k;
            if k == 10 {
                let (w, h) = (215.0, 96.0);
                gl.rrect(cx - w / 2.0, cy - h / 2.0, w, h, h / 2.0, if f { FOC } else { [1.0, 1.0, 1.0, 0.16] });
                gl.icon(ic::BACKSPACE, cx, cy, 40, true, if f { BLACK } else { FOC });
            } else {
                let r = if f { 52.0 } else { 48.0 };
                gl.circle(cx, cy, r, if f { FOC } else { [1.0, 1.0, 1.0, 0.16] });
                let d = if k == 9 { "0".to_string() } else { (k + 1).to_string() };
                let w = gl.measure(&d, 32, 0);
                gl.text(&d, cx - w / 2.0, cy + 12.0, 32, 0, if f { BLACK } else { FOC }, 100.0);
            }
        }
        // panneau « Besoin d'aide pour déverrouiller ce compte ? »
        if p.help {
            gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.6]);
            gl.rrect(1200.0, 36.0, 683.0, 1007.0, 36.0, [0.13, 0.13, 0.13, 1.0]);
            let px = 1236.0;
            let n = gl.text_wrap("Besoin d'aide pour déverrouiller ce compte ?", px, 108.0, 48.0, 36, 2, FOC, 611.0, 2);
            let yy = 108.0 + 48.0 * n as f32 + 12.0;
            let m = gl.text_wrap(
                "Reconnectez-vous ci-dessous avec ce compte (google.com/device) pour le déverrouiller : le code sera retiré.",
                px,
                yy,
                42.0,
                30,
                0,
                [0.75, 0.75, 0.75, 1.0],
                611.0,
                4,
            );
            let ey = yy + 42.0 * m as f32 + 30.0;
            self.avatar(gl, &ch, &name, px, ey - 28.0, 56.0);
            gl.text(&email, px + 74.0, ey + 10.0, 30, 0, FOC, 540.0);
            gl.icon(ic::HELP, px + 18.0, 838.0, 36, false, FOC);
            gl.text_wrap("Un autre compte Google ne peut pas déverrouiller celui-ci", px + 48.0, 834.0, 42.0, 28, 0, [0.85, 0.85, 0.85, 1.0], 560.0, 2);
            gl.rrect(px, 912.0, 611.0, 96.0, 16.0, FOC);
            gl.text("Se connecter", px + 24.0, 972.0, 30, 1, BLACK, 560.0);
        }
        self.draw_toast(gl, 1010.0);
        gl.present([0.0, 0.0, 0.0, 1.0]);
    }

    pub(super) fn key_pin(&mut self, k: i32) -> bool {
        let Some(mut p) = self.pin.take() else { return false };
        let unlock = matches!(p.mode, PIN_UNLOCK | PIN_DISABLE);
        if p.help {
            match k {
                4 | 111 => p.help = false,
                23 | 66 | 96 => {
                    // reconnexion du compte (google.com/device) : le code est retiré
                    let dev = p.dev.clone();
                    self.relogin(&dev);
                    return true;
                }
                _ => {}
            }
            self.pin = Some(p);
            return true;
        }
        let digit = match k {
            7..=16 => Some((k - 7) as u8),
            144..=153 => Some((k - 144) as u8),
            _ => None,
        };
        let (row, col) = (p.sel / 3, p.sel % 3);
        match k {
            _ if digit.is_some() => p.push(digit.unwrap()),
            67 => {
                p.dig.pop();
            }
            4 | 111 => {
                if p.mode == PIN_CONFIRM {
                    p = Pin::new(&p.dev, PIN_CREATE);
                } else {
                    return true; // écran fermé
                }
            }
            21 if p.left => {}
            21 if col == 0 && unlock => p.left = true,
            21 if p.sel == 10 => p.sel = 9,
            21 => p.sel = p.sel.saturating_sub(if col > 0 { 1 } else { 0 }),
            22 if p.left => p.left = false,
            22 if p.sel == 9 => p.sel = 10,
            22 if p.sel < 9 && col < 2 => p.sel += 1,
            19 if !p.left && row > 0 => p.sel = if p.sel == 10 { 7 } else { p.sel - 3 },
            20 if !p.left && p.sel < 9 => p.sel = if p.sel >= 6 { if col == 0 { 9 } else { 10 } } else { p.sel + 3 },
            23 | 66 | 96 if p.left => p.help = true,
            23 | 66 | 96 => match p.sel {
                10 => {
                    p.dig.pop();
                }
                9 => p.push(0),
                s => p.push(s as u8 + 1),
            },
            _ => {}
        }
        if p.dig.len() == 4 {
            let code = std::mem::take(&mut p.dig);
            match p.mode {
                PIN_CREATE => {
                    p = Pin { first: code, ..Pin::new(&p.dev, PIN_CONFIRM) };
                }
                PIN_CONFIRM => {
                    if code == p.first {
                        super::set_pin(&self.c, &p.dev, Some(&code));
                        self.pinfo.clear();
                        if p.dev == self.c.dev {
                            self.unlocked = true;
                        }
                        self.toast("Verrouillage du compte activé");
                        return true;
                    }
                    self.toast("Les codes ne correspondent pas : recommencez");
                    p = Pin::new(&p.dev, PIN_CREATE);
                }
                _ => {
                    if !super::pin_ok(&self.c, &p.dev, &code) {
                        self.toast("Code incorrect");
                    } else if p.mode == PIN_DISABLE {
                        super::set_pin(&self.c, &p.dev, None);
                        self.pinfo.clear();
                        self.toast("Verrouillage du compte désactivé");
                        return true;
                    } else {
                        let dev = p.dev.clone();
                        self.picker = None;
                        self.acct_panel = None;
                        if dev != self.c.dev {
                            self.switch_profile(&dev);
                        }
                        self.unlocked = true;
                        return true;
                    }
                }
            }
        }
        self.pin = Some(p);
        true
    }

    /// Code oublié : le compte est reconnecté par google.com/device (verrou retiré, liaison oubliée).
    /// La connexion se fait sur un nouveau profil (comme l'ajout d'un compte) : le compte verrouillé n'est jamais
    /// remplacé. Même compte : verrou retiré et retour à ses paramètres (unlock_back) ; autre compte : ajouté.
    fn relogin(&mut self, dev: &str) {
        let c = self.c.clone();
        let (ch, name) = super::prof_info(&c, dev).map(|i| (i.0, i.1)).unwrap_or_default();
        let start = self.picker.as_ref().is_none_or(|p| p.2);
        let _ = std::fs::write(format!("{}/unlock.txt", c.base), format!("{dev}\t{ch}\t{}\t{}", name.replace('\t', " "), start as u8));
        self.pin = None;
        self.picker = None;
        self.acct_panel = None;
        self.add_account();
    }

    /// Compte connecté après « Besoin d'aide ? » : si c'est le compte verrouillé, son verrou est retiré, le profil
    /// temporaire supprimé, et on revient au panneau de ses paramètres (« Désactivé »), là où on était.
    pub(super) fn unlock_back(&mut self, id: &str) -> bool {
        let c = self.c.clone();
        let Some((odev, och, _, start)) = super::read_unlock(&c) else { return false };
        if c.dev == odev {
            return false;
        }
        let _ = std::fs::remove_file(format!("{}/unlock.txt", c.base));
        if och.is_empty() || id != och {
            // autre compte : ajouté à la TV (connexion normale)
            return false;
        }
        super::set_pin(&c, &odev, None);
        let tmp = c.dev.clone();
        let _ = net::http(&c.srv, &format!("/v1/logout?dev={tmp}"));
        let mut v = super::profiles(&c);
        v.retain(|d| *d != tmp);
        super::save_profiles(&c, &v);
        if tmp != c.dev0 {
            let _ = std::fs::remove_dir_all(&c.files);
        }
        self.switch_profile(&odev);
        self.unlocked = true;
        self.open_picker(start);
        self.acct_panel = Some((odev, 0, None));
        self.toast("Verrouillage du compte désactivé");
        true
    }

    /// Page Paramètres (mise en page de l'appli TV) : titre gras 45, liste à gauche (intertitres, pastille
    /// blanche 420×76 sur l'entrée sélectionnée), trait à 589, à droite icône, titre, description et choix.
    /// Touches de l'éditeur d'adresse du serveur : haut/bas entre le champ et les boutons, gauche/droite entre
    /// les boutons, OK sur le champ ouvre le clavier de la TV.
    pub(super) fn key_sed(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        let Some(e) = self.sed.as_mut() else { return false };
        // fenêtre « Demander l'accès » : champ du prénom, Annuler, Envoyer
        if e.ask {
            match k {
                4 | 111 => {
                    e.ask = false;
                    e.foc = 2;
                }
                19 => e.foc = 0,
                20 if e.foc == 0 => e.foc = 2,
                21 if e.foc == 2 => e.foc = 1,
                22 if e.foc == 1 => e.foc = 2,
                _ if ok && e.foc == 0 => {
                    let t = e.name.clone();
                    self.ime_open = true;
                    self.ime_sel = None;
                    crate::jv::ime_mode(3, &t);
                }
                _ if ok && e.foc == 1 => {
                    e.ask = false;
                    e.foc = 2;
                }
                _ if ok && e.foc == 2 && !e.name.trim().is_empty() => {
                    e.ask = false;
                    e.foc = 2;
                    e.waiting = true;
                    e.msg = "Envoi de la demande…".into();
                    let g = ACCESS_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                    let (t, who) = (net::srv_norm(&e.text), format!("{}@{}", e.name.trim(), tv_model()));
                    thread::spawn(move || access_flow(t, who, g));
                }
                _ => {}
            }
            return true;
        }
        match k {
            // Retour : écran d'accueil = quitter l'appli (Android) ; Paramètres = l'ancienne adresse reste
            4 | 111 if e.onb => {
                ACCESS_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return false;
            }
            4 | 111 => {
                ACCESS_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.sed = None;
                self.set_in = false;
            }
            19 => e.foc = 0,
            20 if e.foc == 0 => e.foc = 1,
            21 if e.foc == 2 => e.foc = 1,
            21 if !e.onb && e.foc <= 1 => {
                ACCESS_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.sed = None;
                self.set_in = false;
            }
            22 if e.foc == 1 => e.foc = 2,
            _ if ok && e.foc == 0 => {
                let t = e.text.clone();
                self.ime_open = true;
                self.ime_sel = None;
                crate::jv::ime_mode(2, &t);
            }
            _ if ok && e.foc == 1 => {
                if e.st != 1 && !e.waiting {
                    e.st = 1;
                    e.msg = "Test en cours…".into();
                    let t = net::srv_norm(&e.text);
                    thread::spawn(move || {
                        // serveur ; puis, hors du réseau local, l'accès déjà accordé (clé gardée) est essayé
                        let r = net::srv_hello(&t).map(|v| {
                            let local = net::is_local(&t);
                            let authed = !local && net::login_saved(&t);
                            (v, local, authed)
                        });
                        send(Ev::SrvTest(t, r));
                    });
                }
            }
            // serveur distant sans accès : fenêtre du prénom
            _ if ok && e.foc == 2 && e.st == 2 && e.need_access() && !e.waiting => {
                e.ask = true;
                e.foc = 0;
            }
            _ if ok && e.foc == 2 && e.st == 2 && !e.waiting => {
                // adresse retenue : enregistrée, puis tout repart dessus sans redémarrer l'appli (Android 10 interdit
                // à une appli fermée de se relancer) : les fils déjà lancés suivent l'alias, le compte est rechargé
                let (t, onb) = (net::srv_norm(&e.text), e.onb);
                let _ = std::fs::write(format!("{}/server.txt", self.c.base), &t);
                // adresse telle que saisie (avec ou sans « https:// »), réaffichée telle quelle
                let _ = std::fs::write(format!("{}/server_txt.txt", self.c.base), &e.text);
                net::REVOKED.store(false, std::sync::atomic::Ordering::Relaxed);
                crate::l!("serveur choisi : {t}");
                net::srv_alias(&self.c.srv, &t);
                self.c.srv = t.clone();
                self.c.onb = false;
                let (dev, sc, si) = (self.c.dev.clone(), self.set_c, self.set_i);
                self.switch_profile(&dev);
                crate::cast::start();
                if !onb {
                    // on reste sur Paramètres › Système › Serveur
                    self.open_settings();
                    (self.set_c, self.set_i, self.set_lv) = (sc, si, true);
                }
                if onb {
                    // accueil terminé : « Qui regarde ? » (ajouter un compte, ou regarder en tant qu'invité)
                    self.open_picker(true);
                } else {
                    self.toast(format!("Serveur : {}", self.srv_text()));
                }
            }
            _ => {}
        }
        true
    }

    /// Adresse du serveur telle que l'utilisateur l'a saisie (sinon l'adresse retenue, sans le port par défaut).
    pub(super) fn srv_text(&self) -> String {
        std::fs::read_to_string(format!("{}/server_txt.txt", self.c.base)).ok().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty() && net::srv_norm(t) == self.c.srv).unwrap_or_else(|| net::srv_show(&self.c.srv))
    }

    /// Réponse de la demande d'accès (fil `access_flow`) : en attente, accordé (validation automatique), refusé.
    pub(super) fn on_access(&mut self, t: &str, st: &str, msg: String) {
        let Some(e) = self.sed.as_mut().filter(|e| net::srv_norm(&e.text) == t) else { return };
        match st {
            "pending" => {
                e.waiting = true;
                e.msg = msg;
            }
            "accepted" => {
                e.waiting = false;
                e.authed = true;
                e.st = 2;
                e.foc = 2;
                e.msg = msg;
                self.key_sed(23);
            }
            _ => {
                e.waiting = false;
                e.st = 3;
                e.msg = msg;
            }
        }
    }

    /// Champ, boutons et état de l'éditeur d'adresse, centrés sur `cx` à partir de `y`.
    pub(super) fn draw_sed(&self, gl: &mut Gl, e: &SrvEd, cx: f32, y: f32) {
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        let (fw, fx) = (PILL_W, cx - PILL_W / 2.0);
        // saisie au clavier de la TV (il couvre le bas de l'écran) : le champ seul, au-dessus du clavier
        if self.ime_open {
            gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.82]);
            let (fx, y) = (gl.w / 2.0 - fw / 2.0, 430.0);
            let (l, shown) = if e.ask { ("Votre prénom ou pseudo", e.name.clone()) } else { ("Adresse du serveur", e.text.clone()) };
            let lw = gl.measure(l, 26, 1);
            gl.text(l, gl.w / 2.0 - lw / 2.0, y - 30.0, 26, 1, TXT, fw);
            gl.rrect(fx, y, fw, 96.0, 20.0, FOC);
            gl.text(&shown, fx + 36.0, y + 60.0, 32, 1, BLACK, fw - 80.0);
            // curseur : à la position donnée par le clavier (flèches), sinon en fin de texte
            let pre = match self.ime_sel {
                Some(p) => String::from_utf16_lossy(&shown.encode_utf16().take(p).collect::<Vec<u16>>()),
                None => shown.clone(),
            };
            let tw = gl.measure(&pre, 32, 1).min(fw - 80.0);
            gl.rect(fx + 38.0 + tw, y + 26.0, 3.0, 44.0, BLACK);
            return;
        }
        // fenêtre « Demander l'accès » : prénom ou pseudo (obligatoire), puis Envoyer
        if e.ask {
            gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.7]);
            let (w, h) = (900.0, 420.0);
            let (px, py) = (gl.w / 2.0 - w / 2.0, gl.h / 2.0 - h / 2.0);
            gl.rrect(px, py, w, h, 28.0, [0.13, 0.13, 0.15, 1.0]);
            let t = "Demander l'accès";
            let tw = gl.measure(t, 40, 2);
            gl.text(t, gl.w / 2.0 - tw / 2.0, py + 76.0, 40, 2, FOC, w);
            let d = "Indiquez votre prénom ou pseudo : l'administrateur du serveur saura qui demande l'accès.";
            for (k, l) in wrap(gl, d, 26, 0, w - 120.0, 2).iter().enumerate() {
                let lw = gl.measure(l, 26, 0);
                gl.text(l, gl.w / 2.0 - lw / 2.0, py + 126.0 + 36.0 * k as f32, 26, 0, TXT, w);
            }
            let (fx, fy, fw2) = (px + 60.0, py + 200.0, w - 120.0);
            let (bw, by) = ((fw2 - 24.0) / 2.0, py + 310.0);
            // sélection qui glisse du champ aux boutons (taille et arrondi suivent)
            let send_ok = !e.name.trim().is_empty();
            let rects = [([fx, fy, fw2, 80.0], 18.0), ([fx, by, bw, 76.0], 38.0), ([fx + bw + 24.0, by, bw, 76.0], 38.0)];
            gl.rrect(fx, fy, fw2, 80.0, 18.0, OPT);
            for r in &rects[1..] {
                gl.rrect(r.0[0], r.0[1], r.0[2], r.0[3], r.1, OPT);
            }
            let (to, rad) = rects[(e.foc as usize).min(2)];
            let g = self.gconf.get(1, to);
            let gr = self.gpkr.get(1, [rad, 0.0, 0.0, 0.0])[0];
            gl.rrect(g[0], g[1], g[2], g[3], gr.min(g[3] / 2.0), if e.foc == 2 && !send_ok { [0.45, 0.45, 0.45, 1.0] } else { FOC });
            let ink = |q: [f32; 4], on: bool| if on { super::mix(FOC, BLACK, cover_k(Some(g), q)) } else { [0.5, 0.5, 0.5, 1.0] };
            let c = ink(rects[0].0, true);
            let (tx, empty) = if e.name.is_empty() { ("Prénom ou pseudo", true) } else { (e.name.as_str(), false) };
            gl.text(tx, fx + 30.0, fy + 51.0, 28, 1, if empty { TXT } else { c }, fw2 - 100.0);
            gl.icon(ic::KEYBOARD, fx + fw2 - 50.0, fy + 40.0, 34, false, c);
            for (i, label) in [(1u8, "Annuler"), (2u8, "Envoyer")] {
                let bx = fx + (bw + 24.0) * (i - 1) as f32;
                let on = i == 1 || send_ok;
                let col = ink(rects[i as usize].0, on);
                let lw = gl.measure(label, 28, 1);
                gl.text(label, bx + (bw - lw) / 2.0, by + 49.0, 28, 1, col, bw);
            }
            return;
        }
        // champ : adresse, crayon à droite
        let f0 = e.foc == 0;
        gl.rrect(fx, y, fw, 96.0, 20.0, if f0 { FOC } else { OPT });
        if !f0 {
            gl.ring(fx, y, fw, 96.0, 20.0, 2.0, [1.0, 1.0, 1.0, 0.25]);
        }
        let c = if f0 { BLACK } else { FOC };
        let t = if e.text.is_empty() { "Adresse du serveur" } else { e.text.as_str() };
        gl.text(t, fx + 36.0, y + 60.0, 32, 1, if e.text.is_empty() { TXT } else { c }, fw - 120.0);
        gl.icon(ic::KEYBOARD, fx + fw - 56.0, y + 48.0, 38, false, c);
        // boutons : Tester, puis Valider / Suivant (serveur local ou accès déjà accordé) ou Demander l'accès
        let by = y + 132.0;
        let bw = (fw - 24.0) / 2.0;
        let next = if e.st == 2 && e.need_access() {
            if e.waiting { "En attente…" } else { "Demander l'accès" }
        } else if e.onb {
            "Suivant"
        } else {
            "Valider"
        };
        for (i, label) in [(1u8, "Tester"), (2u8, next)] {
            let bx = fx + (bw + 24.0) * (i - 1) as f32;
            let on = i == 1 || (e.st == 2 && !e.waiting);
            let foc = e.foc == i;
            let bg = if foc && on { FOC } else if foc { [0.45, 0.45, 0.45, 1.0] } else { OPT };
            gl.rrect(bx, by, bw, 84.0, 42.0, bg);
            let col = if foc && on { BLACK } else if on { FOC } else { [0.5, 0.5, 0.5, 1.0] };
            let w = gl.measure(label, 30, 1);
            gl.text(label, bx + (bw - w) / 2.0, by + 53.0, 30, 1, col, bw);
        }
        // état du test / de la demande
        if !e.msg.is_empty() {
            let (ic_, col) = match e.st {
                2 if e.waiting => (ic::REFRESH, TXT),
                2 => (ic::CHECK, [0.35, 0.85, 0.45, 1.0]),
                3 => (ic::CLOSE, [1.0, 0.42, 0.42, 1.0]),
                _ => (ic::REFRESH, TXT),
            };
            let w = gl.measure(&e.msg, 26, 1).min(fw - 60.0);
            let x = cx - (w + 44.0) / 2.0;
            gl.icon(ic_, x + 16.0, by + 150.0, 32, false, col);
            gl.text(&e.msg, x + 44.0, by + 160.0, 26, 1, col, fw - 60.0);
        } else if e.st == 0 {
            let h = "Testez l'adresse avant de continuer";
            let w = gl.measure(h, 24, 0);
            gl.text(h, cx - w / 2.0, by + 160.0, 24, 0, TXT, fw);
        }
    }

    /// Écran d'accueil (premier lancement) : bienvenue, choix du serveur, Tester puis Suivant.
    pub(super) fn draw_onb(&mut self, gl: &mut Gl) {
        let Some(e) = self.sed.take() else { return };
        gl.grad(0.0, 0.0, gl.w, gl.h, [0.06, 0.06, 0.07, 1.0], [0.2, 0.03, 0.05, 1.0]);
        let cx = gl.w / 2.0;
        let lt = self.logo(gl, false);
        gl.image_rgba(lt, cx - 96.0, 154.0, 192.0, 192.0, 1.0);
        let center = |gl: &mut Gl, t: &str, y: f32, px: u16, f: u8, c: Rgba| {
            let w = gl.measure(t, px, f).min(1600.0);
            gl.text(t, cx - w / 2.0, y, px, f, c, 1600.0);
        };
        center(gl, "Bienvenue sur Ultimate Smart Tube", 432.0, 52, 2, FOC);
        center(gl, "Choisissez le serveur Ultimate Agent Tube de votre réseau. L'adresse proposée convient à la plupart", 492.0, 26, 0, TXT);
        center(gl, "des installations : testez-la, puis continuez.", 530.0, 26, 0, TXT);
        self.draw_sed(gl, &e, cx, 590.0);
        self.sed = Some(e);
        gl.present(BGC0);
    }

    /// Session web à lier (aucune liée, ou expirée) : pastilles rouges sur Paramètres (menu), la catégorie et l'entrée.
    pub(super) fn web_alert(&self) -> bool {
        !self.guest() && (self.web_bad || self.web_cookie.is_none())
    }

    /// Profil invité (« Regarder en tant qu'invité ») : identifiant « g » + celui de la TV.
    pub(super) fn guest(&self) -> bool {
        self.c.dev.starts_with('g')
    }

    /// Valeur actuelle d'une entrée, affichée sous son nom (liste) et dans l'aperçu d'une catégorie.
    fn set_value(&self, e: &SetE) -> String {
        match e {
            SetE::Choice { key, opts, .. } => {
                let cur = self.pref(key);
                opts.iter().find(|o| o.1 == cur).map_or(String::new(), |o| opt_label(key, o.0, o.1).into_owned())
            }
            SetE::Sections => "Ordre et sections affichées".into(),
            SetE::Look { id: 1, .. } => {
                let k = |p: crate::paint::Paint| match p {
                    crate::paint::Paint::Solid(_) => "unie",
                    _ => "dégradé",
                };
                if self.bar_mode() == "one" { format!("Couleur unique ({})", k(self.paint("bar_one"))) } else { "Comme YouTube".into() }
            }
            SetE::Look { id: 2, .. } => match self.paint("frame") {
                crate::paint::Paint::Solid(c) => format!("#{}", crate::paint::hex(c).to_uppercase()),
                crate::paint::Paint::Lin { .. } => "Dégradé".into(),
                crate::paint::Paint::Sides(_) => "Un par côté".into(),
            },
            SetE::Look { .. } => match self.pref("pbtn_off").split(',').filter(|x| !x.is_empty()).count() {
                0 => "Tous affichés".into(),
                1 => "1 masqué".into(),
                n => format!("{n} masqués"),
            },
            SetE::Sponsor => "Par catégorie".into(),
            SetE::SbFull => {
                let n = SBV_CATS.iter().filter(|c| !self.sbv(c.0).1.is_empty()).count();
                match n {
                    0 => "Étiquettes".into(),
                    1 => "1 catégorie masquée".into(),
                    n => format!("{n} catégories masquées"),
                }
            }
            SetE::Block => match self.blocks().len() {
                0 => "Vide".into(),
                1 => "1 élément".into(),
                n => format!("{n} éléments"),
            },
            SetE::Admin => match self.adm.st {
                2 if self.adm.ok => "Administrateur".into(),
                2 => "Pas d'accès".into(),
                _ => format!("Nom de code de cette TV : {}", net::tv_code()),
            },
            SetE::Action { id: 6, .. } => match (&self.web_cookie, &self.web_name) {
                _ if self.web_bad => "Session expirée".into(),
                (Some(_), Some(n)) => format!("Liée : {n}"),
                (Some(_), None) => "En vérification".into(),
                _ => "Aucune session liée".into(),
            },
            SetE::Info { id: 1, .. } => format!("v{}", option_env!("UT_VN").unwrap_or(env!("CARGO_PKG_VERSION"))),
            SetE::Action { id: 8, .. } => self.srv_text(),
            SetE::Action { id: 11, .. } => match self.def_accs().get(self.def_sel().wrapping_sub(1)) {
                Some(a) => a.2.clone(),
                None => "Désactivé".into(),
            },
            SetE::Info { .. } => self.c.srv.clone(),
            _ => String::new(),
        }
    }

    /// Paramètres en deux niveaux (la liste plate devenait trop longue) : d'abord les catégories (icône, nom ;
    /// à droite leur résumé et toutes leurs valeurs actuelles), puis les entrées d'une catégorie (nom et valeur
    /// actuelle) avec, à droite, le choix comme avant (grande icône, description, pilules).
    pub(super) fn draw_settings(&mut self, gl: &mut Gl, sx: f32) {
        // icône du moment fort (SponsorBlock → Passages) chargée d'avance
        let _ = self.dpad_tex(gl);
        const BGC: Rgba = [0.059, 0.059, 0.059, 1.0];
        const DIM: Rgba = [0.67, 0.67, 0.67, 1.0];
        let (lx, lw) = (146.0 + sx, 520.0);
        let x0 = lx + 24.0;
        if !self.set_lv {
            // catégories ; le fond blanc glisse d'une catégorie à l'autre (comme le menu de gauche)
            self.aset.set(0.0);
            let cats = set_cats();
            let at = cats.iter().position(|&c| c == self.set_c).unwrap_or(0);
            let sy = self.set_hl(0, 250.0 + 92.0 * at as f32);
            let bar = self.set_bar;
            if !self.rail && !bar {
                gl.rrect(lx, sy - 40.0, lw, 80.0, 16.0, FOC);
            }
            for (n, &c) in cats.iter().enumerate() {
                let SetE::Cat { name, icon, .. } = SETTINGS[c] else { continue };
                let y = 250.0 + 92.0 * n as f32;
                let foc = c == self.set_c && !self.rail && !bar;
                if c == self.set_c && self.rail {
                    gl.rrect(lx, y - 40.0, lw, 80.0, 16.0, [1.0, 1.0, 1.0, 0.1]);
                }
                // texte noir à mesure que le fond passe dessous
                let over = if self.rail || bar { 0.0 } else { (1.0 - (y - sy).abs() / 60.0).clamp(0.0, 1.0) };
                let col = super::mix(FOC, BLACK, over);
                gl.icon(icon, x0 + 18.0, y, 36, foc, col);
                gl.text(name, x0 + 62.0, y + 11.0, 30, 1, col, lw - 110.0);
                gl.icon(ic::CHEVRON_RIGHT, lx + lw - 34.0, y, 32, false, super::mix(DIM, BLACK, over));
                // catégorie qui contient la session web à lier : pastille rouge
                let (a, b) = cat_range(c);
                if self.web_alert() && SETTINGS[a..b].iter().any(|e| matches!(e, SetE::Action { id: 6, .. })) {
                    gl.circle(lx + lw - 72.0, y, 9.0, RED_DOT);
                }
            }
        } else {
            // entrées de la catégorie : nom, puis valeur actuelle en gris
            let (a, b) = cat_range(self.set_c);
            let pitch = 96.0;
            let k = (self.set_i - a) as f32;
            self.aset.set((232.0 + pitch * k - 960.0).max(0.0));
            let off = self.aset.v;
            let inside = self.set_in || self.sed.is_some();
            let sy = self.set_hl(1_000_000 + self.set_c, 250.0 + pitch * k - off);
            if !inside && !self.rail {
                gl.rrect(lx, sy - 42.0, lw, 84.0, 16.0, FOC);
            }
            for i in a..b {
                let y = 250.0 + pitch * (i - a) as f32 - off;
                if !(150.0..1120.0).contains(&y) {
                    continue;
                }
                let e = &SETTINGS[i];
                let (title, icon) = match e {
                    SetE::Choice { title, icon, .. } | SetE::Info { title, icon, .. } | SetE::Action { title, icon, .. } | SetE::Look { title, icon, .. } => (*title, *icon),
                    SetE::Sponsor => ("Passages", ic::SKIP_NEXT),
                    SetE::Sections => ("Sections du menu", ic::VIEW_LIST),
                    SetE::Admin => ("Administration du serveur", ic::TUNE),
                    SetE::Block => ("Liste noire", ic::VISIBILITY_OFF),
                    SetE::SbFull => ("Vidéo entière", ic::VISIBILITY),
                    SetE::Cat { .. } => continue,
                };
                let foc = i == self.set_i && !inside && !self.rail;
                if i == self.set_i && (inside || self.rail) {
                    gl.rrect(lx, y - 42.0, lw, 84.0, 16.0, [1.0, 1.0, 1.0, 0.1]);
                }
                let v = self.set_value(e);
                let over = if inside || self.rail {
                    0.0
                } else {
                    (1.0 - (y - sy).abs() / 60.0).clamp(0.0, 1.0)
                };
                let col = super::mix(FOC, BLACK, over);
                gl.icon(icon, x0 + 18.0, y, 36, foc, col);
                let tx = x0 + 62.0;
                if v.is_empty() {
                    gl.text(title, tx, y + 10.0, 28, 1, col, lw - 110.0);
                } else {
                    gl.text(title, tx, y - 2.0, 28, 1, col, lw - 110.0);
                    gl.text(&v, tx, y + 30.0, 22, 0, super::mix(DIM, [0.25, 0.25, 0.25, 1.0], over), lw - 110.0);
                }
                // session web à lier (aucune, ou expirée) : pastille rouge
                if matches!(e, SetE::Action { id: 6, .. }) && self.web_alert() {
                    gl.circle(lx + lw - 30.0, y, 9.0, RED_DOT);
                }
            }
        }
        // en-tête : « Paramètres », puis « › Catégorie » une fois entré
        gl.rect(0.0, 0.0, 1920.0, 170.0, BGC);
        if self.set_lv {
            let SetE::Cat { name, .. } = SETTINGS[self.set_c] else { return };
            let w = gl.text("Paramètres", 172.0 + sx, 119.0, 45, 2, DIM, 900.0);
            gl.icon(ic::CHEVRON_RIGHT, 172.0 + sx + w + 30.0, 103.0, 48, false, DIM);
            gl.text(name, 172.0 + sx + w + 62.0, 119.0, 45, 2, FOC, 1200.0);
        } else {
            let w = gl.text("Paramètres", 172.0 + sx, 119.0, 45, 2, FOC, 900.0);
            // micro et barre « Rechercher dans les paramètres » à droite du titre ; la sélection glisse
            const SB: Rgba = [0.153, 0.153, 0.153, 1.0];
            let lab = if self.set_bar && self.set_mic { "Recherche vocale" } else { "Rechercher dans les paramètres" };
            let mx = (172.0 + sx + w + 60.0).max(620.0 + sx);
            let bw = gl.measure("Rechercher dans les paramètres", 36, 2) + 130.0;
            let (mr, br) = ([mx, 66.0, 72.0, 72.0], [mx + 90.0, 66.0, bw, 72.0]);
            gl.circle(mx + 36.0, 102.0, 36.0, SB);
            gl.rrect(br[0], 66.0, bw, 72.0, 36.0, SB);
            let btn = (self.set_bar && !self.rail).then(|| (if self.set_mic { mr } else { br }, 36.0));
            let hl = self.top_glide(gl, 4, btn);
            gl.icon(ic::MIC, mx + 36.0, 101.0, 42, false, super::mix(FOC, BLACK, cover_k(hl, mr)));
            let kb = cover_k(hl, br);
            gl.icon(ic::SEARCH, br[0] + 44.0, 102.0, 36, false, super::mix(FOC, BLACK, kb));
            gl.text(lab, br[0] + 80.0, 114.0, 36, 2, super::mix([0.6, 0.6, 0.6, 1.0], BLACK, kb), bw - 90.0);
        }
        gl.rect(lx + lw + 23.0, 192.0, 3.0, 888.0, [0.16, 0.16, 0.16, 1.0]);
        // colonne de droite : défile vers le haut ou le bas, dans le sens du déplacement (l'ancienne part,
        // la nouvelle arrive)
        let cx = 1305.0 + sx * 0.5;
        let t = (self.seti_at.elapsed().as_secs_f32() / 0.26).min(1.0);
        if t >= 1.0 {
            return self.draw_set_right(gl, cx);
        }
        let k = 1.0 - (1.0 - t).powi(3);
        let (a0, d) = (gl.alpha, 260.0 * self.seti_dir);
        if let Some(p) = self.seti_prev.filter(|_| self.seti_dir != 0.0) {
            let keep = (self.set_c, self.set_i);
            if p >= 10_000 {
                self.set_c = p - 10_000;
            } else {
                self.set_i = p;
            }
            gl.alpha = a0 * (1.0 - k);
            gl.oy = -d * k;
            self.draw_set_right(gl, cx);
            (self.set_c, self.set_i) = keep;
        }
        gl.alpha = a0 * k;
        gl.oy = d * (1.0 - k);
        self.draw_set_right(gl, cx);
        gl.alpha = a0;
        gl.oy = 0.0;
        // ce qui monte ne passe pas sur l'en-tête
        gl.rect(1100.0 + sx, 0.0, 820.0, 170.0, BGC);
    }

    /// Paramètres : fond de la sélection (y visé) ; posé sans glisser en changeant de niveau ou de page.
    fn set_hl(&mut self, key: usize, ty: f32) -> f32 {
        if key != self.aseth_k || self.page_at.elapsed().as_secs_f32() < 0.05 {
            self.aseth_k = key;
            self.aseth.snap(ty);
        } else {
            self.aseth.set(ty);
        }
        self.aseth.v
    }

    /// Choix d'un réglage (colonne de droite) : boutons, sélection blanche qui glisse d'un choix à l'autre et
    /// défilement amorti (listes plus longues que l'écran : les choix entrent et sortent en fondu).
    /// `row(gl, i, y, encre)` dessine le contenu du choix i.
    fn set_pills(&self, gl: &mut Gl, px: f32, oy: f32, pp: f32, ph: f32, n: usize, vis: usize, first: usize, mut row: impl FnMut(&mut Gl, usize, f32, Rgba)) {
        let pw = PILL_W;
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        let key = self.set_i as u64 + 1;
        let scroll = self.gsets.get(key, [first as f32 * pp, 0.0, 0.0, 0.0])[0];
        let a0 = gl.alpha;
        // fondu des choix qui sortent de la fenêtre visible (défilement)
        let fade = |y: f32| {
            let l = y - oy;
            let out = (-l).max(l - pp * (vis - 1) as f32).max(0.0);
            (1.0 - out / (pp * 0.7)).clamp(0.0, 1.0)
        };
        for i in 0..n {
            let y = oy + pp * i as f32 - scroll;
            let f = fade(y);
            if f > 0.0 {
                gl.alpha = a0 * f;
                gl.rrect(px, y, pw, ph, ph / 2.0, OPT);
            }
        }
        // sélection : posée d'un coup en entrant (pas de glissement depuis la liste de gauche), puis glisse d'un
        // choix à l'autre
        let hl = if self.set_in {
            let g = self.gsetp.get(key, [px, oy + pp * self.set_o as f32, pw, ph]);
            let g = [g[0], g[1] - scroll, g[2], g[3]];
            gl.alpha = a0 * fade(g[1]);
            gl.rrect(g[0], g[1], g[2], g[3], ph / 2.0, FOC);
            Some(g)
        } else {
            self.gsetp.reset();
            None
        };
        for i in 0..n {
            let y = oy + pp * i as f32 - scroll;
            let f = fade(y);
            if f <= 0.0 {
                continue;
            }
            gl.alpha = a0 * f;
            let k = cover_k(hl, [px, y, pw, ph]);
            row(gl, i, y, super::mix(FOC, BLACK, k));
        }
        gl.alpha = a0;
    }

    /// Colonne de droite des Paramètres : aperçu de la catégorie, ou détail du réglage sélectionné.
    fn draw_set_right(&self, gl: &mut Gl, cx: f32) {
        const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
        if !self.set_lv {
            // aperçu de la catégorie : icône, nom, résumé, puis chaque entrée avec sa valeur actuelle
            let SetE::Cat { name, icon, desc } = SETTINGS[self.set_c] else { return };
            gl.circle(cx, 290.0, 96.0, [0.16, 0.16, 0.16, 1.0]);
            gl.icon(icon, cx, 290.0, 110, true, FOC);
            let tw = gl.measure(name, 50, 2).min(1100.0);
            gl.text(name, cx - tw / 2.0, 488.0, 50, 2, FOC, 1100.0);
            let dw = gl.measure(desc, 26, 0).min(1100.0);
            gl.text(desc, cx - dw / 2.0, 540.0, 26, 0, TXT, 1100.0);
            let (a, b) = cat_range(self.set_c);
            let (bx, bw) = (cx - 400.0, 800.0);
            let n = (b - a).min(9);
            if n > 0 {
                gl.rrect(bx, 584.0, bw, 30.0 + 50.0 * n as f32, 24.0, [0.13, 0.13, 0.13, 1.0]);
            }
            for (j, e) in SETTINGS[a..b].iter().take(n).enumerate() {
                let title = match e {
                    SetE::Choice { title, .. } | SetE::Info { title, .. } | SetE::Action { title, .. } | SetE::Look { title, .. } => *title,
                    SetE::Sponsor => "Passages",
                    SetE::Sections => "Sections du menu",
                    SetE::Admin => "Administration du serveur",
                    SetE::Block => "Liste noire",
                    SetE::SbFull => "Vidéo entière",
                    SetE::Cat { .. } => continue,
                };
                let y = 634.0 + 50.0 * j as f32;
                let v = self.set_value(e);
                let vw = gl.measure(&v, 24, 1).min(330.0);
                gl.text(title, bx + 32.0, y, 24, 0, TXT, bw - vw - 90.0);
                gl.text(&v, bx + bw - 32.0 - vw, y, 24, 1, FOC, 330.0);
            }
            return;
        }
        // détail à droite
        if let SetE::Sections = SETTINGS[self.set_i] {
            return self.draw_sections(gl, cx);
        }
        if let SetE::Sponsor = SETTINGS[self.set_i] {
            return self.draw_sponsor(gl, cx);
        }
        if let SetE::Admin = SETTINGS[self.set_i] {
            return self.draw_admin(gl, cx);
        }
        if let SetE::Block = SETTINGS[self.set_i] {
            return self.draw_block(gl, cx);
        }
        if let SetE::SbFull = SETTINGS[self.set_i] {
            return self.draw_sbfull(gl, cx);
        }
        if let SetE::Look { id, .. } = SETTINGS[self.set_i] {
            return self.draw_look(gl, cx, id);
        }
        let (title, desc, icon) = match &SETTINGS[self.set_i] {
            SetE::Choice { title, desc, icon, .. } | SetE::Info { title, desc, icon, .. } | SetE::Action { title, desc, icon, .. } => (*title, *desc, *icon),
            SetE::Cat { .. } | SetE::Sections | SetE::Sponsor | SetE::Admin | SetE::Block | SetE::SbFull | SetE::Look { .. } => return,
        };
        gl.circle(cx, 290.0, 96.0, [0.16, 0.16, 0.16, 1.0]);
        gl.icon(icon, cx, 290.0, 110, true, FOC);
        let tw = gl.measure(title, 50, 2).min(1200.0);
        gl.text(title, cx - tw / 2.0, 488.0, 50, 2, FOC, 1200.0);
        for (k, l) in wrap(gl, desc, 26, 0, 900.0, 2).iter().enumerate() {
            let w = gl.measure(l, 26, 0);
            gl.text(l, cx - w / 2.0, 540.0 + 38.0 * k as f32, 26, 0, TXT, 900.0);
        }
        let oy = 600.0 + if desc.len() > 70 { 38.0 } else { 0.0 };
        // boutons de 760 px (les libellés longs tiennent) ; 5 choix et plus : boutons moins hauts pour en montrer
        // davantage (l'horloge en a 5, tous visibles)
        let many = matches!(&SETTINGS[self.set_i], SetE::Choice { opts, .. } if opts.len() as f32 * 108.0 > 1075.0 - oy);
        let (ph, pp) = if many { (80.0, 92.0) } else { (96.0, 108.0) };
        let (pw, px) = (PILL_W, cx - PILL_W / 2.0);
        let pill = |gl: &mut Gl, i: usize, label: &str, on: bool, foc: bool, sw: Option<Rgba>| {
            let y = oy + pp * i as f32;
            gl.rrect(px, y, pw, ph, ph / 2.0, if foc { FOC } else { OPT });
            let c = if foc { BLACK } else { FOC };
            let mut lx = px + 58.0;
            if let Some(s) = sw {
                // pastille de la couleur (liseré sombre pour le blanc sur fond blanc)
                gl.circle(lx + 14.0, y + ph / 2.0, 17.0, [0.0, 0.0, 0.0, 0.5]);
                gl.circle(lx + 14.0, y + ph / 2.0, 15.0, s);
                lx += 48.0;
            }
            gl.text(label, lx, y + ph / 2.0 + 10.0, 30, 1, c, px + pw - 110.0 - lx);
            if on {
                gl.icon(ic::CHECK, px + pw - 66.0, y + ph / 2.0, 40, false, c);
            }
        };
        match &SETTINGS[self.set_i] {
            SetE::Choice { key, opts, .. } => {
                let cur = self.pref(key).to_owned();
                // longues listes (couleurs) : défilement pour garder le choix visé à l'écran, flèches haut / bas
                // quand des choix sont cachés au-dessus ou au-dessous ; sélection qui glisse, défilement amorti
                let vis = (((1075.0 - oy) / pp) as usize).max(1);
                let ci = opts.iter().position(|o| o.1 == cur).unwrap_or(usize::MAX);
                let at = if self.set_in { self.set_o } else { ci.min(opts.len().saturating_sub(1)) };
                let first = if opts.len() > vis { (at + 1).saturating_sub(vis) } else { 0 };
                let key = *key;
                self.set_pills(gl, px, oy, pp, ph, opts.len(), vis, first, |gl, i, y, c| {
                    let (l, v) = opts[i];
                    let mut lx = px + 58.0;
                    if key == "barcolor" {
                        let sw = if v == "yt" { [1.0, 0.0, 0.2, 1.0] } else { bar_rgba(v) };
                        gl.circle(lx + 14.0, y + ph / 2.0, 17.0, [0.0, 0.0, 0.0, 0.5]);
                        gl.circle(lx + 14.0, y + ph / 2.0, 15.0, sw);
                        lx += 48.0;
                    }
                    gl.text(&opt_label(key, l, v), lx, y + ph / 2.0 + 10.0, 30, 1, c, px + pw - 110.0 - lx);
                    if i == ci {
                        gl.icon(ic::CHECK, px + pw - 66.0, y + ph / 2.0, 40, false, c);
                    }
                });
                // chevron (haut ou bas) à droite des boutons
                let chev = |gl: &mut Gl, x: f32, y: f32, up: bool| {
                    let d = if up { -9.0 } else { 9.0 };
                    gl.line((x - 14.0, y - d / 2.0), (x, y + d), 4.0, TXT);
                    gl.line((x, y + d), (x + 14.0, y - d / 2.0), 4.0, TXT);
                };
                if first > 0 {
                    chev(gl, px + pw + 44.0, oy + ph / 2.0, true);
                }
                if first + vis < opts.len() {
                    let yl = oy + pp * (vis - 1) as f32 + ph / 2.0;
                    chev(gl, px + pw + 44.0, yl, false);
                    let more = format!("+{}", opts.len() - first - vis);
                    gl.text(&more, px + pw + 26.0, yl + 50.0, 22, 1, TXT, 80.0);
                }
            }
            SetE::Action { id: 11, .. } => {
                // « Désactivé » puis chaque compte de la TV : avatar + pseudo (comme le bouton de la session web)
                let accs = self.def_accs();
                let cur = self.def_sel();
                let n = accs.len() + 1;
                let vis = (((1075.0 - oy) / pp) as usize).max(1);
                let at = if self.set_in { self.set_o } else { cur };
                let first = if n > vis { (at + 1).saturating_sub(vis) } else { 0 };
                self.set_pills(gl, px, oy, pp, ph, n, vis, first, |gl, i, y, c| {
                    let mut lx = px + 58.0;
                    let name = if i == 0 { "Désactivé" } else { accs[i - 1].2.as_str() };
                    if i > 0 {
                        let a = &accs[i - 1];
                        self.avatar(gl, &a.1, &a.2, px + 40.0, y + ph / 2.0 - 26.0, 52.0);
                        lx = px + 110.0;
                    }
                    gl.text(name, lx, y + ph / 2.0 + 10.0, 30, 1, c, px + pw - 110.0 - lx);
                    if i == cur {
                        gl.icon(ic::CHECK, px + pw - 66.0, y + ph / 2.0, 40, false, c);
                    }
                });
            }
            SetE::Action { id: 8, button, .. } => match &self.sed {
                Some(e) => self.draw_sed(gl, e, cx, oy),
                None => pill(gl, 0, button, false, self.set_in, None),
            },
            SetE::Action { button, id, .. } => {
                let linked = if *id == 6 && !self.web_bad && self.web_cookie.is_some() { self.web_name.clone() } else { None };
                if let Some(n) = linked {
                    // session liée : avatar du compte + pseudo dans le bouton ; survolé : « · Re-lier ? » (OK : QR code)
                    let foc = self.set_in;
                    gl.rrect(px, oy, pw, ph, ph / 2.0, if foc { FOC } else { OPT });
                    let c = if foc { BLACK } else { FOC };
                    let key = self.me.as_ref().map_or(String::new(), |m| m.0.clone());
                    self.avatar(gl, &key, &n, px + 40.0, oy + ph / 2.0 - 26.0, 52.0);
                    let lx = px + 110.0;
                    let room = pw - 150.0;
                    let re = " · Re-lier ?";
                    let rw = if foc { gl.measure(re, 30, 1) } else { 0.0 };
                    let nw = gl.measure(&n, 30, 1).min(room - rw);
                    gl.text(&n, lx, oy + ph / 2.0 + 10.0, 30, 1, c, room - rw);
                    if foc {
                        gl.text(re, lx + nw, oy + ph / 2.0 + 10.0, 30, 1, c, rw + 4.0);
                    }
                } else {
                    pill(gl, 0, button, false, self.set_in, None);
                }
                if *id == 6 && self.web_name.is_none() || *id == 6 && self.web_bad {
                    // pas (ou plus) de session : son état sous le bouton
                    let st = match (&self.web_cookie, &self.web_name) {
                        _ if self.web_bad => "Session expirée : liez-la de nouveau".to_owned(),
                        (Some(_), None) => "Session reçue, en vérification".to_owned(),
                        _ => "Aucune session liée : historique non envoyé".to_owned(),
                    };
                    let sw = gl.measure(&st, 26, 1);
                    gl.text(&st, cx - sw / 2.0, oy + 150.0, 26, 1, TXT, 900.0);
                }
                if *id == 4 {
                    if let Some(c) = &self.cast_code {
                        let w = gl.measure(c, 64, 2);
                        gl.text(c, cx - w / 2.0, oy + 210.0, 64, 2, FOC, 900.0);
                        let h = "Code valable quelques minutes";
                        let hw = gl.measure(h, 24, 0);
                        gl.text(h, cx - hw / 2.0, oy + 258.0, 24, 0, TXT, 900.0);
                    }
                }
            }
            SetE::Info { id, .. } => {
                let v = match id {
                    0 => String::new(),
                    1 => format!("Version {}", option_env!("UT_VN").unwrap_or(env!("CARGO_PKG_VERSION"))),
                    _ => self.c.srv.clone(),
                };
                let w = gl.measure(&v, 32, 2).min(PILL_W - 60.0);
                gl.rrect(cx - PILL_W / 2.0, oy, PILL_W, 96.0, 48.0, OPT);
                gl.text(&v, cx - w / 2.0, oy + 59.0, 32, 2, FOC, PILL_W - 60.0);
            }
            SetE::Cat { .. } | SetE::Sections | SetE::Sponsor | SetE::Admin | SetE::Block | SetE::SbFull | SetE::Look { .. } => {}
        }
        if self.set_confirm {
            let (q, b) = if matches!(SETTINGS[self.set_i], SetE::Action { id: 7, .. }) {
                ("Oublier la session web ? Il faudra la lier à nouveau", "Oublier")
            } else {
                ("Se déconnecter de cette TV ?", "Se déconnecter")
            };
            gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.6]);
            let (w, h) = (860.0, 300.0);
            let (x, y) = ((gl.w - w) / 2.0, (gl.h - h) / 2.0);
            gl.rrect(x, y, w, h, 28.0, [0.13, 0.13, 0.13, 1.0]);
            gl.text(q, x + 48.0, y + 84.0, 34, 1, WHITE, w - 96.0);
            let bw = gl.measure(b, 26, 1) + 56.0;
            gl.rrect(x + w - bw - 48.0, y + h - 104.0, bw, 60.0, 30.0, WHITE);
            gl.text(b, x + w - bw - 20.0, y + h - 64.0, 26, 1, BLACK, bw);
        }
    }

    /// Repère des sous-titres affichés (pour ne redessiner qu'au changement).
    pub(super) fn cue_key(&self) -> (usize, usize) {
        let t = crate::play_pos_ms().unwrap_or(0);
        let n = self.cues.iter().filter(|c| c.0 <= t && t < c.0 + c.1).count();
        let last = self.cues.iter().rposition(|c| c.0 <= t && t < c.0 + c.1).unwrap_or(usize::MAX);
        (n, last)
    }

    /// Sous-titres (comme l'appli TV) : texte blanc sur fond noir translucide, centré en bas ; remontés au-dessus
    /// des commandes quand elles sont affichées. Au plus les 2 derniers textes actifs.
    pub(super) fn draw_cc(&self, gl: &mut Gl, raised: bool) {
        if self.cues.is_empty() || self.cc_sel.is_none() {
            return;
        }
        let t = crate::play_pos_ms().unwrap_or(0);
        let act: Vec<&(i64, i64, String)> = self.cues.iter().filter(|c| c.0 <= t && t < c.0 + c.1).collect();
        let lines: Vec<String> = act.iter().rev().take(2).rev().flat_map(|c| c.2.split(" ⏎ ").map(str::to_owned).collect::<Vec<_>>()).collect();
        let lines: Vec<String> = lines.into_iter().rev().take(3).rev().collect();
        let a = gl.alpha;
        gl.alpha = 1.0;
        // style choisi dans les réglages : taille, couleur, fond, position
        let px: u16 = match self.pref("cc_size") {
            "s" => 30,
            "l" => 50,
            "xl" => 60,
            _ => 40,
        };
        let col: Rgba = match self.pref("cc_color") {
            "yellow" => [1.0, 0.92, 0.23, 1.0],
            "cyan" => [0.3, 0.95, 1.0, 1.0],
            "green" => [0.4, 1.0, 0.4, 1.0],
            _ => WHITE,
        };
        let bg: Rgba = match self.pref("cc_bg") {
            "full" => [0.0, 0.0, 0.0, 1.0],
            "none" => [0.0; 4],
            _ => [0.03, 0.03, 0.03, 0.75],
        };
        let lh = px as f32 * 1.45;
        let base = match self.pref("cc_pos") {
            "mid" => 800.0,
            "top" => 140.0 + lh * lines.len() as f32,
            _ => 1000.0,
        };
        let bottom = if raised && base > 620.0 { 620.0 } else { base };
        let n = lines.len();
        for (i, l) in lines.iter().enumerate() {
            let w = gl.measure(l, px, 1).min(1700.0);
            let y = bottom - lh * (n - 1 - i) as f32;
            if bg[3] > 0.0 {
                gl.rect(960.0 - w / 2.0 - 12.0, y - px as f32 * 1.1, w + 24.0, lh, bg);
            } else {
                // sans fond : ombre portée pour rester lisible
                gl.text(l, 960.0 - w / 2.0 + 2.0, y + 2.0, px, 1, [0.0, 0.0, 0.0, 0.9], 1700.0);
            }
            gl.text(l, 960.0 - w / 2.0, y, px, 1, col, 1700.0);
        }
        gl.alpha = a;
    }

    fn sheet_len(&self) -> usize {
        match self.sheet {
            1 => self.cc_tracks.len() + 1,
            3 => SLEEPS.len(),
            4 => 10 + (self.cur_tracks().len() > 1) as usize,
            5 => self.qual_opts().len(),
            6 => VOLS.len(),
            7 => 6,
            8 => self.menu_tracks().len(),
            9 => self.reasons.len().max(1),
            10 => self.reasons.get(self.reason_i).map_or(1, |r| r.2.len()),
            11 => FEEDBACK.len() + 1,
            12 => self.spls.len().max(1),
            _ => SPEEDS.len(),
        }
    }

    /// État du minuteur pour le menu (« 23 min », « fin de la vidéo », « désactivé »).
    fn sleep_label(&self) -> String {
        if self.sleep_end {
            return "à la fin de la vidéo".into();
        }
        match self.sleep_at {
            Some(t) => {
                let m = t.saturating_duration_since(Instant::now()).as_secs().div_ceil(60);
                if m >= 60 { format!("{} h {:02}", m / 60, m % 60) } else { format!("{m} min") }
            }
            None => "désactivé".into(),
        }
    }

    /// Panneau du lecteur (sous-titres ou vitesse) : haut/bas, OK choisit, Retour ou gauche ferme.
    fn key_sheet(&mut self, k: i32) -> bool {
        let n = self.sheet_len();
        // liste raccourcie entre-temps (Short suivant) : le choix reste dedans
        self.sheet_i = self.sheet_i.min(n.saturating_sub(1));
        match k {
            // Retour dans un sous-menu ouvert depuis « Paramètres » : on y revient (comme YouTube)
            4 | 111 | 21 if self.sheet == 10 => {
                self.sheet = 9;
                self.sheet_i = self.reason_i;
            }
            4 | 111 | 21 if self.sheet != 4 && self.sheet != 7 && self.sheet_back.is_some() => {
                self.sheet_i = self.sheet_back.take().unwrap_or(0);
                self.sheet = if self.reel { 7 } else { 4 };
            }
            4 | 111 | 21 => self.sheet = 0,
            19 => self.sheet_i = self.sheet_i.saturating_sub(1),
            20 => self.sheet_i = (self.sheet_i + 1).min(n.saturating_sub(1)),
            23 | 66 | 96 => {
                if self.sheet == 7 {
                    match self.sheet_i {
                        0 => self.open_save(Some(0)),
                        1 => {
                            self.sheet_back = Some(1);
                            self.sheet = 1;
                            self.sheet_i = self.cc_sel.and_then(|s| self.cc_tracks.iter().position(|t| t.0 == s)).map_or(0, |p| p + 1);
                            if let Some(id) = self.playing_id.clone() {
                                refresh_cc_list(&self.c, &id);
                            }
                        }
                        2 => {
                            let cur = self.cur_track();
                            self.sheet_back = Some(2);
                            self.sheet = 8;
                            self.sheet_i = self.menu_tracks().iter().position(|x| x.0 == cur).unwrap_or(0);
                        }
                        3 => {
                            if self.reasons.is_empty() || self.creport.take().is_some() {
                                self.reasons.clear();
                                fetch_reasons(&self.c);
                            }
                            self.sheet_back = Some(3);
                            self.sheet = 9;
                            self.sheet_i = 0;
                        }
                        4 => {
                            self.sheet_back = Some(4);
                            self.sheet = 11;
                            self.sheet_i = 0;
                        }
                        _ => self.geek = !self.geek,
                    }
                    return true;
                }
                if self.sheet == 8 {
                    // piste audio : on relit à la même position avec la piste choisie (rien à faire pour la piste en cours)
                    let cur = self.cur_track();
                    if let (Some(t), Some(id)) = (self.cur_tracks().get(self.sheet_i).cloned().filter(|t| t.0 != cur), self.playing_id.clone()) {
                        self.a_force = Some((id.clone(), t.0));
                        let pos = crate::play_pos_ms().unwrap_or(0);
                        self.res.remove(&id);
                        self.cast_at = Some((id.clone(), pos.max(1001)));
                        let at = self.playing.as_ref().and_then(|p| p.at);
                        self.play(id, at);
                        self.toast(format!("Piste audio : {}", t.1));
                    }
                    self.sheet = 0;
                    return true;
                }
                if self.sheet == 9 || self.sheet == 10 {
                    // Signaler : motif (puis motif secondaire), confirmation avant l'envoi
                    let Some(r) = self.reasons.get(if self.sheet == 9 { self.sheet_i } else { self.reason_i }).cloned() else { return true };
                    // commentaire : un seul niveau de motifs
                    if let Some((vid, cid)) = self.creport.clone() {
                        self.confirm = Some((format!("creport:{vid}:{cid}:{}", r.0), r.1.clone()));
                        self.sheet = 0;
                        return true;
                    }
                    if self.sheet == 9 && !r.2.is_empty() {
                        self.reason_i = self.sheet_i;
                        self.sheet = 10;
                        self.sheet_i = 0;
                        return true;
                    }
                    let (sid, label) = match self.sheet {
                        10 => r.2.get(self.sheet_i).map(|s| (s.0.clone(), format!("{} : {}", r.1, s.1))).unwrap_or_default(),
                        _ => (String::new(), r.1.clone()),
                    };
                    let id = self.playing_id.clone().unwrap_or_default();
                    self.confirm = Some((format!("report:{id}:{}:{sid}", r.0), label));
                    self.sheet = 0;
                    return true;
                }
                if self.sheet == 12 {
                    // coche / décoche : le panneau reste ouvert (comme l'appli TV)
                    let id = self.spls_for.clone();
                    if let Some(p) = self.spls.get_mut(self.sheet_i) {
                        p.2 = !p.2;
                        let (pl, on, name) = (p.0.clone(), p.2, p.1.clone());
                        let msg = if on { format!("Enregistrée dans « {name} »") } else { format!("Retirée de « {name} »") };
                        menu_act(&self.c, format!("/v1/pl_set?id={id}&pl={pl}&on={}", on as u8), Some(msg));
                    }
                    return true;
                }
                if self.sheet == 11 && self.sheet_i >= FEEDBACK.len() {
                    // message dicté : écoute, puis confirmation avant l'envoi
                    self.sheet = 0;
                    self.vfor = 3;
                    self.start_voice();
                    self.toast("Je vous écoute : dites votre message");
                    return true;
                }
                if self.sheet == 11 {
                    let id = self.playing_id.clone().unwrap_or_default();
                    let k = FEEDBACK[self.sheet_i];
                    menu_act(&self.c, format!("/v1/feedback?id={id}&v={}&k={}", enc(option_env!("UT_VN").unwrap_or(env!("CARGO_PKG_VERSION"))), enc(k)), Some("Merci ! Avis envoyé".into()));
                    self.sheet = 0;
                    return true;
                }
                if self.sheet == 4 {
                    // vidéo doublée : « Piste audio » après « Audio » (les entrées suivantes descendent d'un cran)
                    let tr = self.cur_tracks().len() > 1;
                    if tr && self.sheet_i == 3 {
                        let cur = self.cur_track();
                        let i = self.cur_tracks().iter().position(|x| x.0 == cur).unwrap_or(0);
                        self.sheet_back = Some(3);
                        self.sheet = 8;
                        self.sheet_i = i;
                        return true;
                    }
                    let real = self.sheet_i;
                    if tr && real > 3 {
                        self.sheet_i -= 1;
                    }
                    self.sheet_gear(real);
                    return true;
                }

                if self.sheet == 6 {
                    // volume : appliqué tout de suite à la vidéo en cours
                    let v = VOLS[self.sheet_i].1;
                    self.set_pref("drc", v);
                    let loud = self.playing_id.as_ref().and_then(|id| self.res.get(id)).map_or(0.0, |r| r.0.loud);
                    let db = match v {
                        "0" => 0.0,
                        "1" => (-loud).min(4.0),
                        _ => (-loud).min(0.0),
                    };
                    crate::set_gain(10f32.powf(db / 20.0));
                    self.sheet_i = self.sheet_back.take().unwrap_or(0);
                    self.sheet = 4;
                    return true;
                }
                if self.sheet == 5 {
                    // qualité pour cette vidéo : on relit à la même position avec la nouvelle limite
                    let h = self.qual_opts().get(self.sheet_i).copied().unwrap_or(0);
                    if let Some(id) = self.playing_id.clone() {
                        self.q_force = (h > 0).then(|| (id.clone(), h));
                        let pos = crate::play_pos_ms().unwrap_or(0);
                        self.res.remove(&id);
                        self.cast_at = Some((id.clone(), pos.max(1001)));
                        let at = self.playing.as_ref().and_then(|p| p.at);
                        self.play(id, at);
                    }
                    self.sheet = 0;
                    return true;
                }
                if self.sheet == 3 {
                    let m = SLEEPS[self.sheet_i].1;
                    self.sleep_end = m == -1;
                    self.sleep_at = (m > 0).then(|| Instant::now() + Duration::from_secs(m as u64 * 60));
                    if m != 0 {
                        self.toast(format!("Minuteur : arrêt {}", if m == -1 { "à la fin de la vidéo".to_string() } else { format!("dans {}", SLEEPS[self.sheet_i].0) }));
                    }
                    self.sheet = 0;
                    return true;
                }
                if self.sheet == 1 {
                    if self.sheet_i == 0 {
                        self.cc_sel = None;
                        self.cues.clear();
                        self.set_pref("cc", "off");
                    } else if let Some((i, lang, ..)) = self.cc_tracks.get(self.sheet_i - 1).cloned() {
                        self.cc_sel = Some(i);
                        self.cues.clear();
                        let id = self.cc_for.clone().unwrap_or_default();
                        fetch_cc(&self.c, &id, i);
                        let l = lang.split('-').next().unwrap_or(&lang).to_owned();
                        self.set_pref("cc", &l);
                        // langue préférée, gardée même si on coupe les sous-titres d'une vidéo
                        self.set_pref("cc_lang", &l);
                    }
                } else {
                    self.speed = SPEEDS[self.sheet_i];
                    crate::set_speed(self.speed);
                    let (ch, sp) = (self.cur_ch.clone(), self.speed);
                    self.keep_chan_speed(&ch, sp);
                }
                self.sheet = 0;
            }
            _ => {}
        }
        self.show_ov();
        true
    }

    /// Menu « Paramètres » du lecteur et ses sous-menus, comme l'appli YouTube : la vidéo se réduit à gauche
    /// (cadre VBOX), à droite le titre en gras (36 px, ligne de base 71) et des cartes 612×96 (x 1254, 12 px
    /// d'écart, arrondi 16) : blanche quand elle est sélectionnée, grise sinon ; icône, titre 30 px, valeur
    /// 22 px en dessous, chevron ou case à cocher à droite. La liste défile sous le titre.
    pub(super) fn draw_sheet(&self, gl: &mut Gl) {
        if self.sheet == 0 {
            return;
        }
        // (icône, titre, valeur, droite : 0 rien, 1 chevron, 2 case vide, 3 case cochée, 4 coche)
        let mut items: Vec<(Option<u32>, String, String, u8)> = Vec::new();
        let title = match self.sheet {
            1 => {
                items.push((None, "Désactivés".into(), String::new(), if self.cc_sel.is_none() { 4 } else { 0 }));
                for t in &self.cc_tracks {
                    items.push((None, t.2.clone(), String::new(), if self.cc_sel == Some(t.0) { 4 } else { 0 }));
                }
                "Sous-titres"
            }
            2 => {
                for sp in SPEEDS {
                    let l = if sp == 1.0 { "Normale".to_string() } else { format!("{sp}").replace('.', ",") + "×" };
                    items.push((None, l, String::new(), if sp == self.speed { 4 } else { 0 }));
                }
                "Vitesse"
            }
            6 => {
                for (l, v) in VOLS {
                    items.push((None, l.to_string(), String::new(), if v == self.pref("drc") { 4 } else { 0 }));
                }
                "Audio"
            }
            5 => {
                let cur = self.q_force.as_ref().filter(|q| self.playing_id.as_deref() == Some(q.0.as_str())).map_or(0, |q| q.1);
                for h in self.qual_opts() {
                    let l = if h == 0 { "Auto".to_owned() } else { format!("{h}p") };
                    items.push((None, l, String::new(), if h == cur { 4 } else { 0 }));
                }
                "Qualité"
            }
            3 => {
                for (l, m) in SLEEPS {
                    let on = (m == -1 && self.sleep_end) || (m == 0 && !self.sleep_end && self.sleep_at.is_none());
                    items.push((None, l.to_string(), String::new(), if on { 4 } else { 0 }));
                }
                "Minuteur de mise en veille"
            }
            8 => {
                let cur = self.cur_track();
                for t in self.menu_tracks() {
                    items.push((None, t.1.clone(), String::new(), if t.0 == cur { 4 } else { 0 }));
                }
                "Piste audio"
            }
            9 => {
                if self.reasons.is_empty() {
                    items.push((None, String::new(), String::new(), 0));
                }
                for r in &self.reasons {
                    items.push((None, r.1.clone(), String::new(), if r.2.is_empty() { 0 } else { 1 }));
                }
                "Signaler la vidéo"
            }
            10 => {
                for s in self.reasons.get(self.reason_i).map(|r| r.2.clone()).unwrap_or_default() {
                    items.push((None, s.1, String::new(), 0));
                }
                "Signaler la vidéo"
            }
            12 => {
                if self.spls.is_empty() {
                    items.push((None, String::new(), String::new(), 0));
                }
                for p in &self.spls {
                    items.push((None, p.1.clone(), String::new(), if p.2 { 6 } else { 5 }));
                }
                "Enregistrer la vidéo"
            }
            11 => {
                for k in FEEDBACK {
                    items.push((None, k.to_string(), String::new(), 0));
                }
                items.push((Some(ic::MIC), "Dicter un message".into(), String::new(), 0));
                "Envoyer un avis sur l'appli"
            }
            7 => {
                let cc = self.cc_sel.and_then(|s| self.cc_tracks.iter().find(|t| t.0 == s)).map_or("Désactivés".to_string(), |t| t.2.clone());
                items.push((Some(ic::BOOKMARK), "Enregistrer dans une playlist".into(), String::new(), 1));
                items.push((Some(ic::CLOSED_CAPTION), "Sous-titres".into(), cc, 1));
                let cur = self.cur_track();
                let tn = self.cur_tracks().into_iter().find(|t| t.0 == cur).map_or("Originale".to_string(), |t| t.1);
                items.push((Some(ic::RECORD_VOICE_OVER), "Piste audio".into(), tn, 1));
                items.push((Some(ic::FLAG), "Signaler".into(), String::new(), 1));
                items.push((Some(ic::FEEDBACK), "Commentaires".into(), String::new(), 1));
                items.push((Some(ic::BUG_REPORT), "Stats pour les nerds".into(), String::new(), if self.geek { 3 } else { 2 }));
                "Plus"
            }
            _ => {
                let cc = self.cc_sel.and_then(|s| self.cc_tracks.iter().find(|t| t.0 == s)).map_or("Désactivés".to_string(), |t| t.2.clone());
                let sp = if self.speed == 1.0 { "Normale".to_string() } else { format!("{}", self.speed).replace('.', ",") + "×" };
                let sl = self.sleep_label();
                let sl = sl[..1].to_uppercase() + &sl[1..];
                // « Auto (1080p) » : la hauteur de la vidéo en cours
                let h = self.playing_id.as_ref().and_then(|id| self.res.get(id)).map_or(0, |r| r.0.h.min(r.0.w));
                let forced = self.q_force.as_ref().filter(|q| self.playing_id.as_deref() == Some(q.0.as_str())).is_some();
                let qv = if forced { format!("{h}p") } else if h > 0 { format!("Auto ({h}p)") } else { "Auto".into() };
                items.push((Some(ic::HD), "Qualité".into(), qv, 1));
                items.push((Some(ic::CLOSED_CAPTION), "Sous-titres".into(), cc, 1));
                let vol = VOLS.iter().find(|v| v.1 == self.pref("drc")).map_or("Normalisé", |v| v.0);
                items.push((Some(ic::VOLUME_UP), "Audio".into(), vol.to_string(), 1));
                if self.cur_tracks().len() > 1 {
                    let cur = self.cur_track();
                    let tn = self.cur_tracks().into_iter().find(|t| t.0 == cur).map_or(String::new(), |t| t.1);
                    items.push((Some(ic::RECORD_VOICE_OVER), "Piste audio".into(), tn, 1));
                }
                items.push((Some(ic::SPEED), "Vitesse".into(), sp, 1));
                items.push((Some(ic::BEDTIME), "Minuteur de mise en veille".into(), sl, 1));
                items.push((Some(ic::REPEAT), "Lire en boucle".into(), String::new(), if self.looping.is_some() { 3 } else { 2 }));
                items.push((Some(ic::ASPECT_RATIO), "Remplir l'écran".into(), String::new(), if self.pref("zoom") == "1" { 3 } else { 2 }));
                items.push((Some(ic::FLAG), "Signaler".into(), String::new(), 1));
                items.push((Some(ic::FEEDBACK), "Commentaires".into(), String::new(), 1));
                items.push((Some(ic::BUG_REPORT), "Stats pour les nerds".into(), String::new(), if self.geek { 3 } else { 2 }));
                "Paramètres"
            }
        };
        let a = gl.alpha;
        gl.alpha = if self.reel { 1.0 } else { self.vid_p().clamp(0.0, 1.0) };
        let bgc: Rgba = if self.reel { self.reel_flat() } else { [0.059, 0.059, 0.059, 1.0] };
        const CARD: Rgba = [1.0, 1.0, 1.0, 0.1];
        const SEL: Rgba = [0.945, 0.945, 0.945, 1.0];
        const DARK: Rgba = [0.059, 0.059, 0.059, 1.0];
        let (cx, cw, ch, step) = (1254.0, 612.0, 96.0, 108.0);
        let sel = self.sheet_i.min(items.len().saturating_sub(1));
        // sélection qui glisse d'une ligne à l'autre (comme le menu) et défilement amorti ; posés à l'ouverture
        // de chaque liste (Paramètres, Sous-titres, Audio…)
        let key = self.sheet as u64 + 1;
        let scroll = self.gsscr.get(key, [(120.0 + step * sel as f32 + ch - 1043.0).max(0.0), 0.0, 0.0, 0.0])[0];
        let hy = self.gsheet.get(key, [cx, 120.0 + step * sel as f32, cw, ch])[1] - scroll;
        // part de la ligne sous la sélection (0 à 1) : couleurs fondues pendant le glissement
        let cover = |y: f32| (1.0 - (y - hy).abs() / step).clamp(0.0, 1.0);
        for (i, (_, _, _, _)) in items.iter().enumerate() {
            let y = 120.0 + step * i as f32 - scroll;
            if y + ch < 120.0 || y > 1080.0 {
                continue;
            }
            gl.rrect(cx, y, cw, ch, 16.0, CARD);
        }
        gl.rrect(cx, hy, cw, ch, 16.0, SEL);
        for (i, (icon, t, v, right)) in items.iter().enumerate() {
            let y = 120.0 + step * i as f32 - scroll;
            if y + ch < 120.0 || y > 1080.0 {
                continue;
            }
            let k = cover(y);
            let fg = super::mix(FOC, DARK, k);
            // « Enregistrer la vidéo » : vignette 71×40 de la playlist devant le nom (mesuré)
            let th = if self.sheet == 12 { self.spls_th.get(i).filter(|u| !u.is_empty()) } else { None };
            let tx = if icon.is_some() { 1350.0 } else if self.sheet == 12 && !self.spls.is_empty() { 1354.0 } else { 1290.0 };
            if let Some(&t) = th.and_then(|u| self.avatars.get(u)) {
                gl.rimage(t, 1278.0, y + 28.0, 71.0, 40.0, 3.0, 1.0);
            }
            if let Some(ic) = icon {
                gl.icon(*ic, 1304.0, y + 48.0, 36, false, fg);
            }
            if v.is_empty() {
                gl.text(t, tx, y + 58.0, 30, 1, fg, 1780.0 - tx);
            } else {
                gl.text(t, tx, y + 43.0, 30, 1, fg, 1780.0 - tx);
                gl.text(v, tx, y + 76.0, 22, 0, super::mix([0.745, 0.745, 0.745, 1.0], [0.38, 0.38, 0.38, 1.0], k), 1780.0 - tx);
            }
            match right {
                1 => gl.icon(ic::CHEVRON_RIGHT, 1825.0, y + 48.0, 36, false, fg),
                2 | 3 => {
                    // case : se remplit puis la coche se trace (décochée : l'inverse)
                    let on = *right == 3;
                    let p = self.chk_anim(&format!("{}:{t}", self.sheet), on);
                    let hole = super::mix(super::mix(bgc, [1.0, 1.0, 1.0, 1.0], 0.1), SEL, k);
                    let e = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
                    // remplissage (0 vide, 1 plein) et tracé de la coche (0 à 1)
                    let (fill, draw) = if on { (e(p / 0.45), e((p - 0.3) / 0.7)) } else { (1.0 - e(p / 0.6), 0.0) };
                    let pop = 1.0 + 0.12 * (std::f32::consts::PI * p).sin() * (p < 1.0) as u8 as f32;
                    let (bx, by, bw, bh) = (1824.0 - 14.0 * pop, y + 47.5 - 14.5 * pop, 28.0 * pop, 29.0 * pop);
                    gl.rrect(bx, by, bw, bh, 3.0, fg);
                    let iw = (bw - 6.0) * (1.0 - fill);
                    let ih = (bh - 6.0) * (1.0 - fill);
                    if iw > 0.5 {
                        gl.rrect(1824.0 - iw / 2.0, y + 47.5 - ih / 2.0, iw, ih, 1.0, hole);
                    }
                    if draw > 0.0 {
                        Self::check_stroke(gl, 1824.0, y + 47.5, pop, draw, hole);
                    }
                }
                4 => gl.icon(ic::CHECK, 1824.0, y + 48.0, 36, false, fg),
                // signet : vide (pas enregistrée) ou plein (enregistrée)
                5 | 6 => gl.icon(ic::BOOKMARK, 1824.0, y + 48.0, 36, *right == 6, fg),
                _ => {}
            }
        }
        // la liste passe sous le titre
        gl.rect(1240.0, 0.0, 680.0, 120.0, bgc);
        gl.text(title, 1255.0, 71.0, 36, 2, FOC, 620.0);
        gl.alpha = a;
    }

    /// Coche animée : avancement (0 à 1) depuis le dernier changement de la case `key` (1 : posée).
    fn chk_anim(&self, key: &str, on: bool) -> f32 {
        let mut m = self.chk.borrow_mut();
        let now = Instant::now();
        let e = m.entry(key.to_owned()).or_insert((on, now - Duration::from_secs(5)));
        if e.0 != on {
            *e = (on, now);
            self.chk_at.set(Some(now));
        }
        (e.1.elapsed().as_millis() as f32 / CHK_MS as f32).min(1.0)
    }

    /// Coche tracée (deux traits, le court puis le long) dans une case centrée sur (x, y) ; `t` : part tracée.
    fn check_stroke(gl: &mut Gl, x: f32, y: f32, s: f32, t: f32, c: Rgba) {
        let a = (x - 8.0 * s, y + 0.5 * s);
        let b = (x - 2.5 * s, y + 6.0 * s);
        let d = (x + 8.5 * s, y - 6.5 * s);
        let (l1, l2) = (((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt(), ((d.0 - b.0).powi(2) + (d.1 - b.1).powi(2)).sqrt());
        let mut rest = t * (l1 + l2);
        let w = 3.6 * s;
        let lerp = |p: (f32, f32), q: (f32, f32), k: f32| (p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k);
        let e1 = lerp(a, b, (rest / l1).min(1.0));
        gl.line(a, e1, w, c);
        gl.circle(a.0, a.1, w / 2.0, c);
        rest -= l1;
        if rest > 0.0 {
            gl.circle(b.0, b.1, w / 2.0, c);
            let e2 = lerp(b, d, (rest / l2).min(1.0));
            gl.line(b, e2, w, c);
            gl.circle(e2.0, e2.1, w / 2.0, c);
        } else {
            gl.circle(e1.0, e1.1, w / 2.0, c);
        }
    }

    pub(super) fn open_menu(&mut self, id: &str, title: &str, sub: &str, short: bool) {
        self.menu = Some(MenuSt { id: id.into(), ch: sub.into(), title: title.into(), sub: sub.into(), items: vec![], pls: vec![], mode: 0, sel: 0, loading: true, short });
        fetch_menu(&self.c, id);
    }

    /// Menu d'options : haut/bas, OK agit, Retour ferme (ou revient aux options depuis les playlists).
    pub(super) fn key_menu(&mut self, k: i32) -> bool {
        let Some(m) = self.menu.as_mut() else { return false };
        let n = if m.mode == 0 { m.items.len() } else { m.pls.len() };
        match k {
            4 | 111 | 21 => {
                if (m.mode == 1 || m.mode == 2) && !m.items.is_empty() {
                    m.mode = 0;
                    m.sel = 0;
                } else {
                    self.menu = None;
                }
            }
            // confirmation : Confirmer / Retour
            19 | 20 if m.mode == 2 => m.sel = (k == 20) as usize,
            23 | 66 | 96 if m.mode == 2 => {
                let (id, conf) = (m.id.clone(), m.sel == 0);
                let i = m.items.iter().find(|x| x.1 == "fbc").map(|x| x.0);
                if conf {
                    self.menu = None;
                    if let Some(i) = i {
                        self.hidden.insert(id.clone(), (i, "Chaîne masquée".into()));
                        menu_fb(&self.c, &id, i);
                    }
                } else {
                    m.mode = 0;
                    m.sel = m.items.iter().position(|x| x.1 == "fbc").unwrap_or(0);
                }
                return true;
            }
            19 => m.sel = m.sel.saturating_sub(1),
            20 => m.sel = (m.sel + 1).min(n.saturating_sub(1)),
            23 | 66 | 96 if !m.loading && n > 0 => {
                let id = m.id.clone();
                if m.mode == 0 {
                    let (i, kind, _, extra) = m.items[m.sel].clone();
                    match kind.as_str() {
                        "play" => {
                            self.menu = None;
                            self.play(id, None);
                        }
                        "fbc" => {
                            m.mode = 2;
                            m.sel = 0;
                        }
                        "pl" => {
                            m.loading = true;
                            fetch_pls(&self.c, &id);
                        }
                        "ch" => {
                            self.menu = None;
                            if self.playing.is_some() {
                                self.chan_ret = self.playing_id.clone();
                                self.stop_playing();
                            }
                            self.open_channel(&extra);
                        }
                        // liste noire de cette TV : la chaîne disparaît des listes
                        "blk" => {
                            self.menu = None;
                            self.block_add(true, &extra);
                        }
                        // « Pas intéressé » (avis) : la carte est remplacée par l'encart « Vidéo masquée »
                        "fb" => {
                            self.menu = None;
                            self.hidden.insert(id.clone(), (i, "Vidéo masquée".into()));
                            menu_fb(&self.c, &id, i);
                        }
                        _ => {
                            self.menu = None;
                            menu_act(&self.c, format!("/v1/menu_do?id={id}&i={i}"), None);
                        }
                    }
                } else {
                    let p = &mut m.pls[m.sel];
                    p.2 = !p.2;
                    let (pl, on, name) = (p.0.clone(), p.2, p.1.clone());
                    let msg = if on { format!("Enregistrée dans « {name} »") } else { format!("Retirée de « {name} »") };
                    menu_act(&self.c, format!("/v1/pl_set?id={id}&pl={pl}&on={}", on as u8), Some(msg));
                }
            }
            _ => {}
        }
        if self.playing.is_some() {
            self.show_ov();
        }
        true
    }

    /// Menu d'options (appli TV) : fenêtre centrée, titre de la vidéo, chaîne, entrées en pastilles.
    /// Menu d'options (appui long), comme l'appli TV (mesuré sur les captures de l'utilisateur) : panneau à droite
    /// sur la page assombrie, miniature 611×341, titre gras sur 3 lignes, « Chaîne • @identifiant », puis cartes
    /// 611×95 tous les 108 px qui défilent sous l'en-tête (blanche sous la sélection). Playlists et
    /// confirmation dans le même panneau.
    pub(super) fn draw_menu(&self, gl: &mut Gl) {
        let Some(m) = &self.menu else { return };
        let a = gl.alpha;
        gl.alpha = 1.0;
        const PANEL: Rgba = [0.094, 0.094, 0.094, 1.0];
        const CARD: Rgba = [0.184, 0.184, 0.184, 1.0];
        gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.6]);
        gl.rrect(1201.0, 37.0, 680.0, 1006.0, 32.0, PANEL);
        let (x, w) = (1236.0, 611.0);
        if m.mode == 2 {
            // confirmation (mesurée sur l'appli TV)
            let (t, txt) = m.items.iter().find(|i| i.1 == "fbc").map(|i| {
                let mut f = i.3.splitn(2, '\u{1}');
                (f.next().unwrap_or("").to_owned(), f.next().unwrap_or("").to_owned())
            }).unwrap_or_default();
            gl.text(&t, x, 106.0, 36, 2, FOC, w);
            for (i, l) in wrap(gl, &txt, 28, 0, w, 3).iter().enumerate() {
                gl.text(l, x, 162.0 + 42.0 * i as f32, 28, 0, TXT, w);
            }
            for k in 0..2 {
                gl.rrect(x, 252.0 + 108.0 * k as f32, w, 94.0, 16.0, CARD);
            }
            let hy = self.gmenu.get(3, [0.0, 252.0 + 108.0 * m.sel.min(1) as f32, 0.0, 0.0])[1];
            gl.rrect(x, hy, w, 94.0, 16.0, FOC);
            for (k, l) in ["Confirmer", "Retour"].iter().enumerate() {
                let y = 252.0 + 108.0 * k as f32;
                let kk = (1.0 - (y - hy).abs() / 108.0).clamp(0.0, 1.0);
                gl.text(l, x + 24.0, y + 58.0, 30, 1, super::mix(FOC, INK, kk), w - 48.0);
            }
            gl.alpha = a;
            return;
        }
        // cartes : options, ou playlists (signet vide / plein)
        let labels: Vec<(String, Option<bool>)> = if m.mode == 0 { m.items.iter().map(|x| (x.2.clone(), None)).collect() } else { m.pls.iter().map(|p| (p.1.clone(), Some(p.2))).collect() };
        let top = 672.0;
        let step = 108.0;
        let sel = m.sel.min(labels.len().saturating_sub(1));
        // sélection qui glisse d'une carte à l'autre, défilement amorti (posés à l'ouverture et au changement de liste)
        let key = 1 + m.mode as u64 + 4 * m.id.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
        let scroll = self.gmscr.get(key, [(top + step * sel as f32 + 95.0 - 1007.0).max(0.0), 0.0, 0.0, 0.0])[0];
        if m.loading && labels.is_empty() {
            let c = skel_c();
            for k in 0..3 {
                gl.rrect(x, top + step * k as f32, w, step - 12.0, 16.0, c);
            }
        }
        // partie visible d'une carte entre l'en-tête et le bas du panneau
        let clip = |y: f32| (y.max(top - 10.0), (y + 95.0).min(1043.0));
        for k in 0..labels.len() {
            let (y0, y1) = clip(top + step * k as f32 - scroll);
            if y1 > y0 {
                gl.rrect(x, y0, w, y1 - y0, 16.0, CARD);
            }
        }
        let hy = if labels.is_empty() {
            self.gmenu.reset();
            f32::MAX
        } else {
            let hy = self.gmenu.get(key, [0.0, top + step * sel as f32, 0.0, 0.0])[1] - scroll;
            let (y0, y1) = clip(hy);
            if y1 > y0 {
                gl.rrect(x, y0, w, y1 - y0, 16.0, FOC);
            }
            hy
        };
        for (k, (l, chk)) in labels.iter().enumerate() {
            let y = top + step * k as f32 - scroll;
            if y >= top - 10.0 && y + 70.0 <= 1043.0 {
                let c = super::mix(FOC, INK, (1.0 - (y - hy).abs() / step).clamp(0.0, 1.0));
                // libellé entier comme l'appli TV (« Enregistrer dans "À regarder plus tard" » tient sur la carte)
                gl.text(l, x + 24.0, y + 58.0, 28, 1, c, if chk.is_some() { w - 100.0 } else { w - 40.0 });
                if let Some(on) = chk {
                    gl.icon(ic::BOOKMARK, x + w - 42.0, y + 47.0, 36, *on, c);
                }
            }
        }
        // en-tête fixe : miniature, titre, chaîne (ou titre du choix des playlists)
        gl.rect(1201.0, 37.0, 680.0, top - 10.0 - 37.0, PANEL);
        gl.rrect(1201.0, 37.0, 680.0, 64.0, 32.0, PANEL);
        if m.mode == 1 {
            gl.text("Enregistrer la vidéo", x, 106.0, 36, 2, FOC, w);
            gl.text_wrap(&m.title, x, 162.0, 42.0, 28, 0, TXT, w, 2);
        } else if m.short {
            // Short (mesuré sur l'appli TV) : miniature verticale 234×342 centrée, titre et chaîne centrés
            let cx = 1201.0 + 680.0 / 2.0;
            match self.tex.get(&format!("s/{}", m.id)).or_else(|| self.tex.get(&m.id)) {
                Some(&t) => gl.rimage(t, cx - 117.0, 72.0, 234.0, 342.0, 16.0, 1.0),
                None => gl.rrect(cx - 117.0, 72.0, 234.0, 342.0, 16.0, CARD),
            }
            let lines = wrap(gl, &m.title, 34, 2, w, 2);
            for (i, l) in lines.iter().enumerate() {
                let lw = gl.measure(l, 34, 2).min(w);
                gl.text(l, cx - lw / 2.0, 473.0 + 48.0 * i as f32, 34, 2, FOC, w);
            }
            let sy = 473.0 + 48.0 * lines.len().max(1) as f32 + 9.0;
            let sw = gl.measure(&m.sub, 28, 0).min(w);
            gl.text(&m.sub, cx - sw / 2.0, sy.min(626.0), 28, 0, TXT, w);
        } else {
            match self.tex.get(&m.id) {
                Some(&t) => gl.rimage(t, x, 72.0, w, 341.0, 13.0, 1.0),
                None => gl.rrect(x, 72.0, w, 341.0, 13.0, CARD),
            }
            let lines = wrap(gl, &m.title, 34, 2, w, 3);
            for (i, l) in lines.iter().enumerate() {
                gl.text(l, x, 473.0 + 48.0 * i as f32, 34, 2, FOC, w);
            }
            let sy = 473.0 + 48.0 * lines.len().max(1) as f32 + 6.0;
            gl.text(&m.sub, x, sy.min(626.0), 28, 0, TXT, w);
        }
        gl.alpha = a;
    }

    /// Aperçu pendant l'avance rapide : miniature de la position visée au-dessus de la barre.
    /// Image de la planche de miniatures à l'instant t (avance rapide), dans le cadre donné.
    fn sb_frame(&mut self, gl: &mut Gl, t: i64, dur: i64, x: f32, y: f32, w: f32, h: f32) {
        let Some((id, sb)) = self.sb.clone() else { return };
        let idx = if sb.live {
            // direct : segment de la position visée
            let seg = self.playing.as_ref().map_or(5000, |p| p.seg).max(1000);
            crate::play::live_seq(t, seg) as usize
        } else if sb.every > 0 {
            ((t / sb.every) as usize).min(sb.n.saturating_sub(1))
        } else {
            ((t * sb.n as i64 / dur.max(1)) as usize).min(sb.n.saturating_sub(1))
        };
        let per = (sb.cols * sb.rows).max(1);
        let (sheet, cell) = (idx / per, idx % per);
        let key = format!("sb/{id}/{sheet}");
        match self.avatars.get(&key) {
            Some(&tx) => {
                let (c, r) = ((cell % sb.cols) as f32, (cell / sb.cols) as f32);
                let (cw, rh) = (1.0 / sb.cols as f32, 1.0 / sb.rows as f32);
                gl.rimage_uv(tx, x, y, w, h, 8.0, [c * cw, r * rh, (c + 1.0) * cw, (r + 1.0) * rh]);
            }
            None => {
                if self.avatar_asked.insert(key.clone()) {
                    fetch_sheet(&self.c, &key, &sb.url.replace("$N", &sheet.to_string()));
                }
            }
        }
    }

    /// Rangée des chapitres de l'avance rapide, comme l'appli YouTube : miniatures 336×188 tous les 354 px (haut
    /// 387), le chapitre visé à la place de l'aperçu (image de l'instant visé), titres en gras 24 px (blanc pour
    /// le chapitre visé, gris sinon), temps dessous ; « Appuyez sur la flèche vers le haut… » au-dessus.
    pub(super) fn draw_chap_strip(&mut self, gl: &mut Gl, t: i64, at: i64, dur: i64) {
        let ci = self.chap_nav.unwrap_or_else(|| self.chapters.iter().rposition(|c| c.0 <= t).unwrap_or(0));
        // comme YouTube : la miniature visée est centrée sur sa position dans la barre, mais la rangée entière reste
        // calée entre les bouts de la barre (la première ne commence pas après 96, la dernière ne finit pas avant
        // 1824) ; elle suit le curseur qui glisse, donc défile en douceur
        // position d'arrivée calculée sur la position choisie ; la rangée y glisse d'un seul mouvement (sortie douce
        // en 250 ms), sans suivre le curseur
        let _ = at;
        let cx = 96.0 + 1728.0 * (t as f32 / dur.max(1) as f32).clamp(0.0, 1.0);
        let n = self.chapters.len();
        let lo = 1824.0 - (n.saturating_sub(1)) as f32 * 354.0 - 336.0;
        // (miniature qui sortirait de l'écran à gauche : calée sur le début de la barre, comme YouTube pour le
        // premier chapitre)
        let fx = if cx - 168.0 < 9.0 { 96.0 } else { cx - 168.0 };
        let off_t = (fx - ci as f32 * 354.0).max(lo.min(96.0));
        let now = Instant::now();
        let cur = |s: &Self| {
            let u = (s.strip_t0.elapsed().as_secs_f32() / 0.25).min(1.0);
            s.strip_from + (s.strip_to - s.strip_from) * (1.0 - (1.0 - u).powi(3))
        };
        if self.strip_seen.elapsed() > Duration::from_millis(150) {
            // rangée qui apparaît : en place tout de suite
            (self.strip_from, self.strip_to) = (off_t, off_t);
            self.strip_t0 = now - Duration::from_secs(1);
        } else if (off_t - self.strip_to).abs() > 0.5 {
            self.strip_from = cur(self);
            self.strip_to = off_t;
            self.strip_t0 = now;
        }
        self.strip_seen = now;
        let off = cur(self);
        let bx = off + ci as f32 * 354.0;
        if self.chap_nav.is_none() {
            let h = "Appuyez sur la flèche vers le haut pour afficher les chapitres";
            let w = gl.measure(h, 24, 0);
            gl.text(h, 960.0 - w / 2.0, 348.0, 24, 0, FOC, 1200.0);
        } else {
            // « ‹ Passez d'un chapitre à un autre › » (chevrons à 29 px du texte)
            let h = "Passez d'un chapitre à un autre";
            let w = gl.measure(h, 24, 0);
            gl.text(h, 960.0 - w / 2.0, 348.0, 24, 0, FOC, 1200.0);
            gl.icon(ic::CHEVRON_LEFT, 960.0 - w / 2.0 - 24.0, 340.0, 26, false, FOC);
            gl.icon(ic::CHEVRON_RIGHT, 960.0 + w / 2.0 + 24.0, 340.0, 26, false, FOC);
        }
        let id = self.playing_id.clone().unwrap_or_default();
        for i in 0..self.chapters.len() {
            let x = bx + (i as f32 - ci as f32) * 354.0;
            if x + 336.0 < 0.0 || x > 1920.0 {
                continue;
            }
            let (y, w, h) = (387.0, 336.0, 188.0);
            if i == ci && self.chap_nav.is_none() {
                self.sb_frame(gl, t, dur, x, y, w, h);
            } else {
                let key = format!("cth/{id}/{i}");
                match (self.avatars.get(&key), self.chap_th.get(i).filter(|u| !u.is_empty())) {
                    (Some(&tx), _) => gl.rimage(tx, x, y, w, h, 8.0, 1.0),
                    (None, Some(u)) => {
                        if self.avatar_asked.insert(key.clone()) {
                            fetch_sheet(&self.c, &key, u);
                        }
                        gl.rrect(x, y, w, h, 8.0, [0.2, 0.2, 0.2, 1.0]);
                    }
                    (None, None) => {
                        let st = self.chapters[i].0;
                        self.sb_frame(gl, st, dur, x, y, w, h);
                    }
                }
            }
            if self.chap_nav == Some(i) {
                gl.ring(x - 9.0, y - 9.0, w + 18.0, h + 18.0, 17.0, 9.0, FOC);
            }
            let title = self.chapters[i].1.clone();
            let col = if i == ci { FOC } else { [0.667, 0.667, 0.667, 1.0] };
            let tw = gl.measure(&title, 24, 2).min(w);
            gl.text(&title, x + (w - tw) / 2.0, 621.0, 24, 2, col, w);
            if i == ci {
                let tm = super::hms(t);
                let mw = gl.measure(&tm, 24, 0);
                gl.text(&tm, x + (w - mw) / 2.0, 657.0, 24, 0, FOC, 300.0);
            }
        }
    }

    pub(super) fn draw_seek_preview(&mut self, gl: &mut Gl, t: i64, at: i64, dur: i64) {
        // comme l'appli YouTube : miniature 335×188 sans bordure, centrée sur le curseur, bas à 575 ; dessous, le
        // chapitre visé (gras 24 px) puis le temps (24 px), centrés. Le cadre suit le curseur qui glisse (at),
        // l'image et le temps sont ceux de la position choisie (t).
        let f = (at as f32 / dur.max(1) as f32).clamp(0.0, 1.0);
        let cx = 96.0 + 1728.0 * f;
        let sbi = self.sb.clone();
        let ratio = sbi.as_ref().map_or(16.0 / 9.0, |(_, sb)| sb.w.max(1.0) / sb.h.max(1.0));
        let (pw, ph) = (335.0, (335.0 / ratio).round());
        let px = (cx - pw / 2.0).clamp(76.0, 1844.0 - pw);
        let py = 575.0 - ph;
        let mid = px + pw / 2.0;
        let chap = self.chapters.iter().rev().find(|c| c.0 <= t).map(|c| c.1.clone());
        let tm = super::hms(t);
        match &chap {
            Some(c) => {
                let w = gl.measure(c, 24, 2).min(600.0);
                gl.text(c, mid - w / 2.0, 621.0, 24, 2, FOC, 600.0);
                let w = gl.measure(&tm, 24, 0);
                gl.text(&tm, mid - w / 2.0, 657.0, 24, 0, FOC, 300.0);
            }
            None => {
                let w = gl.measure(&tm, 24, 0);
                gl.text(&tm, mid - w / 2.0, 621.0, 24, 0, FOC, 300.0);
            }
        }
        let Some((id, sb)) = sbi else { return };
        let idx = if sb.live {
            // direct : segment de la position visée
            let seg = self.playing.as_ref().map_or(5000, |p| p.seg).max(1000);
            crate::play::live_seq(t, seg) as usize
        } else if sb.every > 0 {
            ((t / sb.every) as usize).min(sb.n.saturating_sub(1))
        } else {
            ((t * sb.n as i64 / dur.max(1)) as usize).min(sb.n.saturating_sub(1))
        };
        let per = (sb.cols * sb.rows).max(1);
        let (sheet, cell) = (idx / per, idx % per);
        let key = format!("sb/{id}/{sheet}");
        match self.avatars.get(&key) {
            Some(&tx) => {
                let (c, r) = ((cell % sb.cols) as f32, (cell / sb.cols) as f32);
                let (cw, rh) = (1.0 / sb.cols as f32, 1.0 / sb.rows as f32);
                gl.rimage_uv(tx, px, py, pw, ph, 8.0, [c * cw, r * rh, (c + 1.0) * cw, (r + 1.0) * rh]);
            }
            None => {
                if self.avatar_asked.insert(key.clone()) {
                    fetch_sheet(&self.c, &key, &sb.url.replace("$N", &sheet.to_string()));
                }
            }
        }
    }

    /// Page d'une playlist (appli TV) : à gauche titre, propriétaire, nombre de vidéos ; à droite la liste verticale
    /// (miniature 284×160, titre, chaîne, méta), la vidéo sélectionnée en haut de la liste.
    fn draw_playlist(&mut self, gl: &mut Gl, _sx: f32, page: &LPage) {
        const DIM: Rgba = [0.67, 0.67, 0.67, 1.0];
        const BTN: Rgba = [0.153, 0.153, 0.153, 1.0];
        let items: Vec<Item> = page.rows.iter().flat_map(|r| r.items.iter().cloned()).collect();
        let cur = self.r.min(items.len().saturating_sub(1));
        // fond (appli TV, mesuré) : miniature de la vidéo sélectionnée en carré au centre (x 420 à 1500),
        // assombrie ; noir de chaque côté. En attendant la liste : la carte de la playlist (sa 1re vidéo).
        let bg = items.get(cur).map(|it| it.id.as_str()).or(page.pre.as_ref().filter(|_| items.is_empty()).map(|p| p.id.as_str()));
        gl.rect(0.0, 0.0, 1920.0, 1080.0, BLACK);
        if let Some(&t) = bg.and_then(|k| self.tex.get(k)) {
            gl.rimage_uv(t, 420.0, 0.0, 1080.0, 1080.0, 0.0, [0.21875, 0.0, 0.78125, 1.0]);
            gl.rect(420.0, 0.0, 1080.0, 1080.0, [0.0, 0.0, 0.0, 0.7]);
            gl.hgrad(420.0, 0.0, 160.0, 1080.0, [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 0.0]);
            gl.hgrad(1340.0, 0.0, 160.0, 1080.0, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
        }
        let mut parts = page.title.split('\u{1}');
        let (title, by) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let desc = parts.next().is_some_and(|d| !d.is_empty());
        // visibilité (carte de la playlist) : cadenas, lien, globe
        let vis = page.pre.as_ref().map(|p| p.ch.as_str()).unwrap_or("");
        let vic = if vis.contains("Priv") { Some(ic::LOCK) } else if vis.contains("Publi") { Some(ic::LANGUAGE) } else { None };
        if items.is_empty() && !page.loading {
            // playlist vide : titre, propriétaire, « Retour », message à droite (appli TV)
            gl.text(title, 144.0, 200.0, 54, 2, FOC, 1600.0);
            let mut mx = 144.0;
            if let Some(i) = vic {
                gl.icon(i, 158.0, 248.0, 28, false, DIM);
                mx = 180.0;
            }
            gl.text(by, mx, 257.0, 24, 0, DIM, 900.0);
            gl.circle(180.0, 324.0, 36.0, FOC);
            gl.icon(ic::ARROW_BACK, 180.0, 324.0, 36, false, BLACK);
            gl.text("Retour", 144.0, 397.0, 22, 1, FOC, 300.0);
            self.draw_empty(gl, 1362.0, 560.0, ic::PLAYLIST_PLAY, "Cette playlist est vide", "Ajoutez-y des vidéos depuis leur menu : elles apparaîtront ici.");
            return;
        }
        if items.is_empty() {
            // squelette : mosaïque, titre, ligne du propriétaire à gauche ; liste à droite (tout arrive d'un coup)
            let c = skel_c();
            gl.rrect(144.0, 144.0, 576.0, 576.0, 16.0, c);
            gl.rrect(144.0, 766.0, 480.0, 52.0, 12.0, c);
            gl.rrect(144.0, 846.0, 340.0, 26.0, 10.0, c);
            gl.circle(180.0, 935.0, 36.0, c);
            for i in 0..5 {
                let y = 144.0 + i as f32 * 198.0;
                gl.rrect(948.0, y, 288.0, 162.0, 12.0, c);
                gl.rrect(1260.0, y + 10.0, 520.0, 32.0, 10.0, c);
                gl.rrect(1260.0, y + 64.0, 240.0, 24.0, 10.0, c);
                gl.rrect(1260.0, y + 102.0, 300.0, 24.0, 10.0, c);
            }
            return;
        }
        // mosaïque 2×2 des 4 premières miniatures (576×576, coins extérieurs arrondis)
        for k in 0..4usize {
            let it = &items[k % items.len()];
            let (x, y) = (144.0 + 288.0 * (k % 2) as f32, 144.0 + 288.0 * (k / 2) as f32);
            match self.tex.get(&it.id) {
                Some(&t) => gl.rimage_part(t, x, y, 288.0, 288.0, [0.21875, 0.0, 0.78125, 1.0], 144.0, 144.0, 576.0, 576.0, 16.0),
                None => gl.rrect_part(x, y, 288.0, 288.0, 144.0, 144.0, 576.0, 576.0, 16.0, [0.15, 0.15, 0.15, 1.0]),
            }
        }
        // titre, propriétaire • vidéos • vues (icône de visibilité), boutons
        let tl = wrap(gl, title, 54, 2, 760.0, 2);
        let ty = 812.0 - 62.0 * (tl.len().max(1) - 1) as f32;
        for (k, l) in tl.iter().enumerate() {
            gl.text(l, 144.0, ty + 62.0 * k as f32, 54, 2, FOC, 800.0);
        }
        let mut mx = 144.0;
        if let Some(i) = vic {
            gl.icon(i, 158.0, 860.0, 28, false, DIM);
            mx = 180.0;
        }
        gl.text(by, mx, 869.0, 24, 0, DIM, 760.0);
        let foc_l = self.plbtn == 0 && !self.rail;
        let mut bx = 180.0;
        if desc {
            let f = self.plbtn == 2;
            gl.circle(bx, 935.0, 36.0, if f { FOC } else { BTN });
            gl.icon(ic::INFO, bx, 935.0, 36, false, if f { BLACK } else { FOC });
            bx += 96.0;
        }
        let f = self.plbtn == 1;
        gl.circle(bx, 935.0, 36.0, if f { FOC } else if self.pl_loop { [0.4, 0.4, 0.4, 1.0] } else { BTN });
        gl.icon(ic::REPEAT, bx, 935.0, 36, false, if f { BLACK } else { FOC });
        // liste (x 948, miniatures 288×162, 198 px par vidéo) ; la sélection reste en haut
        let ry = self.ay.v;
        for (i, it) in items.iter().enumerate() {
            let y = 144.0 + (i as f32 - ry) * 198.0;
            if y < -200.0 {
                continue;
            }
            if y > 1080.0 {
                break;
            }
            let foc = i == self.r && foc_l;
            match self.tex.get(&it.id) {
                Some(&t) => gl.rimage(t, 948.0, y, 288.0, 162.0, 12.0, 1.0),
                None => gl.rrect(948.0, y, 288.0, 162.0, 12.0, [0.15, 0.15, 0.15, 1.0]),
            }
            if foc {
                gl.ring(940.0, y - 8.0, 304.0, 178.0, 20.0, 7.0, FOC);
                // vidéo sélectionnée : menu de l'appui long
                *self.foc_card.borrow_mut() = Some((it.id.clone(), 948.0, y, 288.0, 162.0));
            }
            if !it.dur.is_empty() {
                let bw = gl.measure(&it.dur, 22, 2) + 14.0;
                gl.rrect(948.0 + 288.0 - 8.0 - bw, y + 162.0 - 40.0, bw, 32.0, 6.0, [0.0, 0.0, 0.0, 0.7]);
                gl.text(&it.dur, 948.0 + 288.0 - 1.0 - bw, y + 162.0 - 16.0, 22, 2, FOC, bw);
            }
            if it.pct > 0 {
                gl.rrect_part(948.0, y + 156.0, 288.0 * it.pct as f32 / 100.0, 6.0, 948.0, y, 288.0, 162.0, 12.0, [1.0, 0.0, 0.2, 1.0]);
            }
            let tl = wrap(gl, &it.title, 34, 2, 580.0, 2);
            for (k, l) in tl.iter().enumerate() {
                gl.text(l, 1260.0, y + 36.0 + 48.0 * k as f32, 34, 2, if foc { FOC } else { TXT }, 600.0);
            }
            let my = y + 36.0 + 48.0 * (tl.len().max(1) - 1) as f32 + 42.0;
            gl.text(&it.ch, 1260.0, my, 24, 0, DIM, 600.0);
            gl.text(&it.meta, 1260.0, my + 38.0, 24, 0, DIM, 600.0);
        }
    }

    pub(super) fn want_img_sized(&mut self, u: &str, w: u32, h: u32) {
        if !u.is_empty() && !self.avatars.contains_key(u) && self.avatar_asked.insert(u.to_owned()) {
            fetch_img_sized(&self.c, u, w, h);
        }
    }

    pub(super) fn want_banner(&mut self, u: &str) {
        if !u.is_empty() && !self.avatars.contains_key(u) && self.avatar_asked.insert(u.to_owned()) {
            fetch_banner(&self.c, u);
        }
    }

    /// Page de chaîne : touches (pas de menu : Retour revient à l'écran précédent).
    pub(super) fn key_channel(&mut self, k: i32) -> bool {
        // menu du bouton « Abonné » ouvert : il a la main (Retour le ferme)
        if self.rdrop.is_some() {
            self.key_drop(k);
            return true;
        }
        // panneau « À propos » : Retour / gauche le ferme
        if self.chan_about {
            if matches!(k, 4 | 111 | 21 | 23 | 66 | 96) {
                self.chan_about = false;
            }
            return true;
        }
        if matches!(k, 4 | 111) {
            self.close_channel();
            return true;
        }
        let n = self.chan_rows.len();
        let ok = matches!(k, 23 | 66 | 96);
        let mix = self.chan.as_ref().and_then(|c| c.mix.clone());
        if self.rdrop.is_some() {
            self.key_drop(k);
            return true;
        }
        let game = self.chan.as_ref().is_some_and(|c| c.game);
        // page d'un jeu : en-tête réduit au bouton S'abonner ; gauche depuis la première carte : retour
        if game && (self.hdr || n == 0) {
            self.hb = 1;
            if matches!(k, 19 | 21 | 22) {
                return true;
            }
        }
        if game && !self.hdr && k == 21 && self.cols.get(self.r).copied().unwrap_or(0) == 0 {
            self.close_channel();
            return true;
        }
        if self.hdr || n == 0 {
            // en-tête (appli TV) : 0 Lire le mix, 1 Abonné, 2 description, 3 micro, 4 recherche
            // sa propre chaîne : pas de bouton S'abonner (description directement au-dessus des rangées)
            let own = self.chan.as_ref().is_some_and(|c| c.own);
            let first = if mix.is_some() { 0 } else if own { 2 } else { 1 };
            match (k, self.hb) {
                (19, 0 | 1) => self.hb = 2,
                (19, 2) => self.hb = 3,
                (20, 3 | 4) => self.hb = 2,
                (20, 2) if first != 2 => self.hb = first,
                (22, 0) if own => {}
                (21, 4) => self.hb = 3,
                (22, 3) => self.hb = 4,
                (21, 1) if mix.is_some() => self.hb = 0,
                (22, 0) => self.hb = 1,
                (20, _) if n > 0 => self.hdr = false,
                _ if ok && self.hb == 2 => self.chan_about = true,
                _ if ok && self.hb >= 3 => {
                    // micro / recherche, comme depuis l'accueil ; Retour revient à la chaîne
                    let mic = self.hb == 3;
                    self.hb = first;
                    self.search_back = Some((self.tab, self.r, self.cols.clone()));
                    self.open_search();
                    if mic {
                        self.start_voice();
                    }
                }
                _ if ok => match (self.hb, mix) {
                    (0, Some(id)) => self.play(id, None),
                    _ => {
                        let ch = self.chan.as_ref().map(|c| c.id.clone()).unwrap_or_default();
                        if self.chan.as_ref().is_some_and(|c| c.subbed) {
                            // abonné : menu des notifications / désabonnement (comme l'appli TV)
                            self.rdrop = Some(match self.reel_notif().as_str() {
                                "all" => 0,
                                "none" => 2,
                                _ => 1,
                            });
                        } else {
                            self.toggle_sub(&ch);
                            // nouvel abonnement : état des notifications redemandé
                            fetch_notif(&self.c, &ch, self.web_cookie.clone());
                        }
                    }
                },
                _ => {}
            }
            return true;
        }
        let c = self.cols.get(self.r).copied().unwrap_or(0);
        let len = self.chan_rows.get(self.r).map_or(0, |r| r.items.len());
        match k {
            19 if self.r == 0 => self.hdr = true,
            19 => self.r -= 1,
            20 if self.r + 1 < n => self.r += 1,
            21 if c > 0 => self.cols[self.r] = c - 1,
            22 if c + 1 < len => self.cols[self.r] = c + 1,
            _ if ok => {
                let it = self.chan_rows.get(self.r).and_then(|r| r.items.get(c)).cloned();
                match it {
                    Some(x) if x.short => self.open_reel_from_row(),
                    // onglet « Vidéos » / « Playlists » : page en grille (Retour revient à la chaîne)
                    Some(x) if x.id.starts_with("UC") && !x.th.is_empty() => {
                        let b = format!("{}~{}~{}", x.id, x.th, enc(&x.title));
                        self.open_from_chan(b);
                    }
                    Some(x) if x.id.len() == 24 && x.id.starts_with("UC") => self.open_channel(&x.id),
                    Some(x) if x.id.starts_with("VL") => self.open_from_chan(x.id),
                    Some(x) => self.play(x.id, Some((self.r, c))),
                    None => {}
                }
            }
            _ => {}
        }
        self.focus_at = Instant::now();
        true
    }

    /// Short (carte verticale 306×458, titre gras 30 sur 2 lignes), mesuré sur l'appli TV.
    fn draw_short(&self, gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool) {
        let (w, h) = (306.0, 458.0);
        if foc && it.id.len() == 11 {
            *self.foc_card.borrow_mut() = Some((it.id.clone(), x, y, w, h));
        }
        if self.pv.as_ref().is_some_and(|p| p.shown && p.id == it.id && (p.rect.0 - x).abs() < 2.0 && (p.rect.1 - y).abs() < 2.0) {
            // aperçu du Short dans sa carte, miniature fondue
            gl.punch(x, y, w, h, 13.0);
            let a = self.pv_fade();
            if a > 0.0 {
                if let Some(&t) = self.tex.get(&format!("s/{}", it.id)) {
                    gl.rimage(t, x, y, w, h, 13.0, a);
                }
            }
        } else {
            match self.tex.get(&format!("s/{}", it.id)) {
                Some(&t) => gl.rimage(t, x, y, w, h, 13.0, 1.0),
                None => gl.rrect(x, y, w, h, 13.0, [0.15, 0.15, 0.15, 1.0]),
            }
        }
        // badge en haut à gauche (« Nouveauté »), mesuré sur l'appli TV (ref 01f) : étiquette blanche de 32 px
        if !it.badges.is_empty() && self.pref("c_badge") != "0" {
            let bw = gl.measure(&it.badges, 23, 1) + 16.0;
            gl.rrect(x + 12.0, y + 13.0, bw, 32.0, 6.0, [0.945, 0.945, 0.945, 1.0]);
            gl.text(&it.badges, x + 20.0, y + 37.0, 23, 1, BLACK, bw);
        }
        if foc {
            gl.ring(x - 8.5, y - 8.5, w + 17.0, h + 17.0, 21.5, 9.0, FOC);
        }
        gl.text_wrap(&it.title, x, y + h + 56.0, 42.0, 30, 2, if foc { FOC } else { TXT }, w, 2);
    }

    /// Page de chaîne de l'appli TV : bannière plein écran (fondue à gauche et en bas), avatar 72, nom gras 36,
    /// « @identifiant • abonnés », description sur 3 lignes, boutons Lire le mix / Abonné, puis les rangées
    /// (cartes 528 px, Shorts verticaux). En descendant, l'en-tête remonte et laisse la place aux rangées.
    /// Page d'un jeu (appli TV, mesuré) : bannière fine en haut (x 156, 168 px de haut), avatar 72, nom et
    /// « S'abonner » sur une ligne (y 192), rangées en dessous (« Direct », « Recommandations »…), flèche retour à
    /// gauche, pas de menu ni de barre de recherche. Tout défile avec les rangées.
    fn draw_game_page(&mut self, gl: &mut Gl, k: &Chan) {
        let rows = self.chan_rows.clone();
        let pitch = |i: usize| {
            let it = &rows[i].items;
            let near = if rows.get(i + 1).is_some_and(|n| n.title.starts_with('\u{6}')) { 110.0 } else { 0.0 };
            (if it.iter().all(|x| x.short) { 740.0 } else { 618.0 }) + sub_dy(&rows[i]) - near
        };
        let ry = self.ay.v.max(0.0);
        let base = (ry.floor() as usize).min(rows.len().saturating_sub(1));
        let cum = |i: usize| (0..i).map(|j| pitch(j)).sum::<f32>();
        let scroll = if rows.is_empty() { 0.0 } else { cum(base) + (ry - base as f32) * pitch(base) };
        for (r, row) in rows.iter().enumerate() {
            let ty = 388.0 + cum(r) - scroll;
            if ty > 1100.0 {
                break;
            }
            if ty < -800.0 {
                continue;
            }
            let foc_row = !self.hdr && r == self.r;
            Self::row_title(gl, row, 156.0, ty, foc_row);
            self.draw_row_items(gl, r, 156.0, ty + sub_dy(row), foc_row);
        }
        // en-tête (défile avec la page)
        let oy = -scroll;
        self.want_banner(&k.banner);
        if let Some(&t) = self.avatars.get(&k.banner) {
            // bande centrale de la bannière 16:9 au format 1764×168
            let h = (1764.0 / 168.0f32).recip() * 16.0 / 9.0;
            gl.rimage_uv(t, 156.0, oy, 1764.0, 168.0, 0.0, [0.0, 0.5 - h / 2.0, 1.0, 0.5 + h / 2.0]);
        }
        match self.avatars.get(&k.id) {
            Some(&t) => gl.rimage(t, 156.0, 192.0 + oy, 72.0, 72.0, 36.0, 1.0),
            None => gl.circle(192.0, 228.0 + oy, 36.0, [0.2, 0.2, 0.2, 1.0]),
        }
        gl.text(&k.name, 252.0, 239.0 + oy, 32, 1, FOC, 1200.0);
        if !k.own {
            let foc = self.hdr;
            let l = if k.subbed { "Abonné" } else { "S\u{2019}abonner" };
            let w = gl.measure(l, 28, 1) + 72.0;
            let x = 1812.0 - w;
            gl.rrect(x, 192.0 + oy, w, 72.0, 36.0, if foc { FOC } else { [0.153, 0.153, 0.153, 1.0] });
            gl.text(l, x + 36.0, 238.0 + oy, 28, 1, if foc { BLACK } else { FOC }, w);
        }
        gl.circle(78.0, 540.0, 36.0, [0.153, 0.153, 0.153, 1.0]);
        gl.icon(ic::ARROW_BACK, 78.0, 540.0, 36, false, FOC);
        if self.rdrop.is_some() {
            self.draw_notif_panel(gl);
        }
        self.draw_toast(gl, 980.0);
        self.draw_confirm(gl);
        gl.present([0.059, 0.059, 0.059, 1.0]);
    }

    pub(super) fn draw_channel(&mut self, gl: &mut Gl) {
        const BGC: Rgba = [0.059, 0.059, 0.059, 1.0];
        const CLEAR: Rgba = [0.059, 0.059, 0.059, 0.0];
        let Some(k) = self.chan.clone() else { return };
        if k.game {
            return self.draw_game_page(gl, &k);
        }
        let a = self.ahdr.v;
        let dyh = -690.0 * (1.0 - a);
        // bannière
        if a > 0.01 {
            if let Some(&t) = self.avatars.get(&k.banner) {
                gl.alpha = a;
                gl.rimage(t, 0.0, 0.0, 1920.0, 1080.0, 0.0, 1.0);
                gl.hgrad(0.0, 0.0, 980.0, 1080.0, BGC, CLEAR);
                gl.grad(0.0, 620.0, 1920.0, 460.0, CLEAR, [0.059, 0.059, 0.059, 0.7]);
                gl.alpha = 1.0;
            }
        }
        // rangées (chaînes rondes, onglets en petites cartes, Shorts verticaux, vidéos et playlists)
        let rows = self.chan_rows.clone();
        let pitch = |i: usize| {
            let it = &rows[i].items;
            // Shorts séparés de leurs vidéos (split_push) : vidéos rapprochées de 110 px
            let near = if rows.get(i + 1).is_some_and(|n| n.title.starts_with('\u{6}')) { 110.0 } else { 0.0 };
            (if it.iter().all(|x| x.short) {
                740.0
            } else if it.iter().all(|x| x.id.starts_with("UC") && !x.th.is_empty()) {
                300.0
            } else if it.iter().any(|x| x.id.starts_with("UC")) {
                656.0
            } else {
                618.0
            }) - near
        };
        let ry = self.ay.v.max(0.0);
        let base = (ry.floor() as usize).min(rows.len().saturating_sub(1));
        let cum = |i: usize| (0..i).map(|j| pitch(j)).sum::<f32>();
        let scroll = if rows.is_empty() { 0.0 } else { cum(base) + (ry - base as f32) * pitch(base) };
        for (r, row) in rows.iter().enumerate() {
            let ty = 222.0 + cum(r) - scroll + 690.0 * a;
            if ty > 1100.0 {
                break;
            }
            if ty < -800.0 {
                continue;
            }
            let foc_row = !self.hdr && r == self.r;
            Self::row_title(gl, row, 96.0, ty, foc_row);
            self.draw_row_items(gl, r, 96.0, ty, foc_row);
        }
        // éléments de l'en-tête sélectionnables : (n° hb, rectangle, bouton ?, libellé, icône) ; dessinés après le
        // bandeau du haut et la sélection qui glisse
        let mut hdr_els: Vec<(usize, [f32; 4], Option<()>, String, Option<u32>)> = Vec::new();
        // en-tête (remonte quand on descend dans les rangées)
        if a > 0.01 {
            gl.alpha = a;
            match self.avatars.get(&k.id) {
                Some(&t) => gl.rimage(t, 96.0, 527.0 + dyh, 72.0, 72.0, 36.0, 1.0),
                None => gl.circle(132.0, 563.0 + dyh, 36.0, [0.2, 0.2, 0.2, 1.0]),
            }
            if k.name.is_empty() {
                gl.rrect(187.0, 527.0 + dyh, 360.0, 36.0, 12.0, skel_c());
            } else {
                gl.text(&k.name, 187.0, 557.0 + dyh, 36, 2, FOC, 1500.0);
            }
            let hw = gl.text(&k.handle, 187.0, 597.0 + dyh, 24, 0, TXT, 700.0);
            if !k.subs_txt.is_empty() {
                let sep = if k.handle.is_empty() { k.subs_txt.clone() } else { format!(" • {}", k.subs_txt) };
                gl.text(&sep, 187.0 + hw, 597.0 + dyh, 24, 0, TXT, 700.0);
            }
            // description : une ligne terminée par « ...plus », pastille blanche quand elle est sélectionnée (422 px)
            let flat = k.desc.replace(" ⏎ ", " ").replace('⏎', " ");
            if !flat.trim().is_empty() {
                let first = wrap(gl, &flat, 27, 0, 300.0, 1).into_iter().next().unwrap_or_default();
                let first = first.trim_end_matches('…').trim_end().to_owned();
                hdr_els.push((2, [80.0, 628.0 + dyh, 422.0, 60.0], None, format!("{first} ...plus"), None));
            }
            if !k.name.is_empty() {
                let mut x = 96.0;
                let cy = 762.0 + dyh;
                let mut btn = |gl: &mut Gl, hb: usize, label: &str, icon: Option<u32>| {
                    let tw = gl.measure(label, 25, 1);
                    let w = if icon.is_some() { 73.0 + tw + 36.0 } else { tw + 72.0 };
                    Self::glass(gl, x, cy - 36.0, w, 72.0, 36.0);
                    hdr_els.push((hb, [x, cy - 36.0, w, 72.0], Some(()), label.to_owned(), icon));
                    x += w + 24.0;
                };
                if k.mix.is_some() {
                    btn(gl, 0, "Lire le mix", Some(ic::SENSORS));
                }
                if k.subbed {
                    let bell = match self.reel_notif().as_str() {
                        "all" => ic::NOTIFICATIONS_ACTIVE,
                        "none" => ic::NOTIFICATIONS_OFF,
                        _ => ic::NOTIFICATIONS,
                    };
                    btn(gl, 1, "Abonné", Some(bell));
                } else if !k.own {
                    btn(gl, 1, "S'abonner", None);
                }
            }
            gl.alpha = 1.0;
        }
        // bandeau du haut : micro et recherche (fond plein une fois l'en-tête parti)
        gl.alpha = 1.0 - a;
        gl.rect(0.0, 0.0, 1920.0, 166.0, BGC);
        gl.alpha = 1.0;
        const SB: Rgba = [0.153, 0.153, 0.153, 1.0];
        gl.circle(132.0, 102.0, 36.0, SB);
        gl.rrect(186.0, 66.0, 630.0, 72.0, 36.0, SB);
        // sélection qui glisse entre micro, recherche, description et boutons de l'en-tête (taille suit)
        let top = if self.hdr && !self.rail { self.hb } else { usize::MAX };
        let top = if self.rdrop.is_some() { 1 } else { top };
        let to = match top {
            3 => Some([96.0, 66.0, 72.0, 72.0]),
            4 => Some([186.0, 66.0, 630.0, 72.0]),
            h => hdr_els.iter().find(|e| e.0 == h).map(|e| e.1),
        };
        let hl = match to {
            Some(t) => Some(self.gchan.get(1, t)),
            None => {
                self.gchan.reset();
                None
            }
        };
        if let Some(h) = hl {
            // dans l'en-tête : atténuée avec lui quand il remonte
            gl.alpha = if h[1] > 166.0 { a } else { 1.0 };
            gl.rrect(h[0], h[1], h[2], h[3], h[3] / 2.0, FOC);
            gl.alpha = 1.0;
        }
        gl.alpha = a;
        for (_, q, b, label, icon) in &hdr_els {
            let col = super::mix(FOC, BLACK, cover_k(hl, *q));
            if b.is_none() {
                gl.text(label, 98.0, q[1] + 39.0, 27, 0, col, 390.0);
                continue;
            }
            let cy = q[1] + 36.0;
            let tx = match icon {
                Some(ic) => {
                    gl.icon(*ic, q[0] + 42.0, cy, 36, false, col);
                    q[0] + 73.0
                }
                None => q[0] + 36.0,
            };
            gl.text(label, tx, cy + 9.0, 25, 1, col, q[2]);
        }
        gl.alpha = 1.0;
        gl.icon(ic::MIC, 132.0, 101.0, 42, false, super::mix(FOC, BLACK, cover_k(hl, [96.0, 66.0, 72.0, 72.0])));
        gl.text("Rechercher", 218.0, 114.0, 36, 2, super::mix(TXT, BLACK, cover_k(hl, [186.0, 66.0, 630.0, 72.0])), 560.0);
        // panneaux de droite : notifications (bouton « Abonné ») ou « À propos » (description)
        if self.rdrop.is_some() {
            self.draw_notif_panel(gl);
        } else if self.chan_about {
            self.draw_chan_about(gl, &k);
        }
        self.draw_toast(gl, 980.0);
        self.draw_confirm(gl);
        self.draw_deco(gl);
        // menu de l'appui long (il s'ouvre ici aussi : sans ce dessin, il restait invisible et prenait les touches)
        self.draw_menu(gl);
        gl.present(BGC);
    }

    pub(super) fn after_comments(&mut self) {
        self.cload = false;
        let _ = Duration::ZERO;
    }
}

/// Heure locale de la TV (fuseau d'Android) : (heures, minutes).
/// Date façon JavaScript (« Sun Nov 22 2026 17:01:45 GMT+0100 (Europe/Paris) »), comme les stats de YouTube.
pub fn date_str() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        const D: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let off = tm.tm_gmtoff / 60;
        let mut zone = [0u8; 92];
        let n = libc::__system_property_get(c"persist.sys.timezone".as_ptr(), zone.as_mut_ptr() as *mut _);
        let z = String::from_utf8_lossy(&zone[..n.max(0) as usize]).into_owned();
        format!(
            "{} {} {:02} {} {:02}:{:02}:{:02} GMT{}{:02}{:02}{}",
            D[tm.tm_wday.clamp(0, 6) as usize],
            M[tm.tm_mon.clamp(0, 11) as usize],
            tm.tm_mday,
            tm.tm_year + 1900,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec,
            if off < 0 { '-' } else { '+' },
            off.abs() / 60,
            off.abs() % 60,
            if z.is_empty() { String::new() } else { format!(" ({z})") }
        )
    }
}

/// Date locale de la TV : (mois 1-12, jour).
pub fn local_md() -> (u32, u32) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        ((tm.tm_mon + 1).max(1) as u32, tm.tm_mday.max(1) as u32)
    }
}

pub fn local_hm() -> (u32, u32) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (tm.tm_hour.max(0) as u32, tm.tm_min.max(0) as u32)
    }
}

/// Chapitres d'une vidéo d'après sa description, avec les règles de YouTube : un horodatage par ligne, le premier à
/// 0:00, au moins trois, dans l'ordre croissant, chacun d'au moins 10 s. Renvoie (début en ms, titre).
pub fn chapters_of(v: &VInfo) -> Vec<(i64, String)> {
    if v.chaps.len() >= 2 { v.chaps.clone() } else { chapters(&v.desc) }
}

pub fn chapters(desc: &[String]) -> Vec<(i64, String)> {
    // « 1:02:03 » / « 12:34 » en tête de ligne (après une puce ou une parenthèse éventuelles)
    fn ts(w: &str) -> Option<i64> {
        let w = w.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']'));
        let parts: Vec<&str> = w.split(':').collect();
        if !(2..=3).contains(&parts.len()) || parts.iter().any(|p| p.is_empty() || p.len() > 2 || !p.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        if parts[1..].iter().any(|p| p.len() != 2) {
            return None;
        }
        let v: Vec<i64> = parts.iter().map(|p| p.parse().unwrap_or(0)).collect();
        if v[1..].iter().any(|x| *x >= 60) {
            return None;
        }
        Some(v.iter().fold(0, |a, x| a * 60 + x) * 1000)
    }
    let mut out: Vec<(i64, String)> = Vec::new();
    for l in desc.iter().flat_map(|d| d.split('\n')) {
        let l = l.trim().trim_start_matches(|c: char| matches!(c, '-' | '•' | '*' | '▶' | '►' | '·')).trim();
        let mut it = l.splitn(2, char::is_whitespace);
        let (Some(first), rest) = (it.next(), it.next()) else { continue };
        let Some(t) = ts(first) else { continue };
        let title = rest.unwrap_or("").trim().trim_start_matches(|c: char| matches!(c, '-' | '–' | '—' | ':' | '|' | '·' | '•')).trim();
        if out.last().is_some_and(|p| t <= p.0) {
            // ordre non croissant : ce ne sont pas des chapitres
            return vec![];
        }
        out.push((t, title.chars().take(80).collect()));
    }
    let ok = out.len() >= 3 && out[0].0 == 0 && out.windows(2).all(|w| w[1].0 - w[0].0 >= 10_000);
    if ok { out } else { vec![] }
}

/// Élément d'écran de fin (vidéo 0, playlist 1, chaîne 2) : position en fraction de l'image, apparition (ms).
#[derive(Clone, Default)]
pub struct Es {
    pub kind: u8,
    pub l: f32,
    pub t: f32,
    pub w: f32,
    pub ar: f32,
    pub a: i64,
    pub b: i64,
    pub id: String,
    /// playlist de l'élément (OK lance sa première vidéo, comme YouTube ; gardée pour une file de lecture)
    #[allow(dead_code)]
    pub list: String,
    pub title: String,
    pub meta: String,
}
pub const ES_CARD: usize = 1000;
pub const ES_X: usize = 1001;

pub fn fetch_endscreen(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(s) = q(&c, &format!("/v1/endscreen?id={id}")) else { return };
        let v: Vec<Es> = s
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                if f.len() < 12 || f[0] != "e" {
                    return None;
                }
                let kind = match f[1] {
                    "VIDEO" => 0,
                    "PLAYLIST" => 1,
                    "CHANNEL" => 2,
                    _ => return None,
                };
                let n = |i: usize| f[i].parse::<f32>().unwrap_or(0.0);
                Some(Es {
                    kind,
                    l: n(2),
                    t: n(3),
                    w: n(4),
                    ar: n(5).max(0.1),
                    a: f[6].parse().unwrap_or(0),
                    b: f[7].parse().unwrap_or(0),
                    id: f[8].into(),
                    list: f[9].into(),
                    title: f[10].into(),
                    meta: f[11].into(),
                })
            })
            .collect();
        send(Ev::Endscreen(id, v));
    });
}

// ---------- pilotage depuis le panneau d'administration du serveur ----------

/// SponsorBlock d'une catégorie d'après des réglages : (affiché sur la barre, action, couleur).
fn sb_cfg_in(p: &HashMap<String, String>, cat: &str) -> (bool, u8, Rgba) {
    let pref = |k: &str| p.get(k).map_or("", |s| s.as_str());
    let def = SB_CATS.iter().find(|c| c.0 == cat).map_or([1.0, 0.6, 0.0, 1.0], |c| c.2);
    let f: Vec<&str> = pref(&format!("sb_{cat}")).split(' ').collect();
    if f.len() == 3 && f[2].len() == 6 {
        let h = |i: usize| u8::from_str_radix(&f[2][i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
        return (f[0] == "1", f[1].parse().unwrap_or(0).min(3), [h(0), h(2), h(4), 1.0]);
    }
    let old = pref("sponsorblock");
    let act = if cat == "poi_highlight" {
        0
    } else {
        match old {
            "off" => 0,
            "sponsor" => 3 * (cat == "sponsor") as u8,
            "all" => 3,
            _ => 3 * matches!(cat, "sponsor" | "selfpromo" | "interaction") as u8,
        }
    };
    (old != "off", act, def)
}

/// Vidéo entière d'une catégorie d'après des réglages : (étiquette, rubriques où elle est masquée).
fn sbv_in(p: &HashMap<String, String>, cat: &str) -> (bool, Vec<String>) {
    let pref = |k: &str| p.get(k).map_or("", |s| s.as_str());
    if let Some((l, pl)) = pref(&format!("sbv_{cat}")).split_once(' ') {
        return (l == "1", pl.split(',').filter(|x| !x.is_empty() && *x != "-").map(str::to_owned).collect());
    }
    match pref("sb_full") {
        "0" => (false, vec![]),
        "hide" => (true, vec!["*".into()]),
        _ => (true, vec![]),
    }
}

/// Serveur suivi par le fil du pilotage (change avec l'adresse choisie dans les Paramètres).
static REMOTE_SRV: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// État à renvoyer au panneau (réglage changé sur la TV, autre profil) : un seul envoi pour une rafale.
static REMOTE_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static IN_REMOTE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// L'état de la TV a changé hors pilotage : il sera renvoyé au panneau (événement « state »).
pub fn remote_dirty() {
    use std::sync::atomic::Ordering::Relaxed;
    if !IN_REMOTE.load(Relaxed) && !REMOTE_SRV.lock().unwrap().is_empty() && !REMOTE_DIRTY.swap(true, Relaxed) {
        send(Ev::Remote("state".into()));
    }
}

/// Fil qui attend les commandes du panneau (un seul pour l'appli) : attente longue sur le serveur courant.
pub fn remote_start(c: &super::Cfg) {
    *REMOTE_SRV.lock().unwrap() = c.srv.clone();
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ON.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    thread::Builder::new()
        .name("remote".into())
        .spawn(|| {
            let mut fails = 0u32;
            loop {
                let srv = REMOTE_SRV.lock().unwrap().clone();
                if srv.is_empty() {
                    thread::sleep(Duration::from_secs(5));
                    continue;
                }
                match net::http(&srv, "/v1/tv/poll?x=1") {
                    Ok(b) => {
                        fails = 0;
                        for l in String::from_utf8_lossy(&b).lines().filter(|l| !l.trim().is_empty()) {
                            send(Ev::Remote(l.to_owned()));
                        }
                    }
                    // serveur injoignable ou trop ancien (pas de pilotage) : nouvel essai de plus en plus espacé
                    // (20 s au plus ; repart aussitôt si le serveur change : sinon la TV restait « hors ligne » dans
                    // le panneau jusqu'à 2 min 40 après une révocation ou un changement de serveur)
                    Err(_) => {
                        fails = (fails + 1).min(3);
                        let t = Instant::now() + Duration::from_millis(2500 << fails);
                        while Instant::now() < t && *REMOTE_SRV.lock().unwrap() == srv {
                            thread::sleep(Duration::from_millis(250));
                        }
                    }
                }
            }
        })
        .ok();
}

/// Chaîne JSON.
fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Réglages d'un profil sans rien appliquer (valeurs par défaut, puis son fichier).
fn prefs_of(files: &str) -> HashMap<String, String> {
    let mut m: HashMap<String, String> = pref_defaults();
    for l in std::fs::read_to_string(format!("{files}/settings.txt")).unwrap_or_default().lines() {
        if let Some((k, v)) = l.split_once('=') {
            m.insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    m
}

/// Actions des Paramètres possibles à distance (les autres demandent quelqu'un devant la TV).
const REMOTE_ACTS: [u8; 6] = [9, 10, 2, 7, 5, 1];

impl St {
    /// Commande du panneau d'administration : appliquée, puis l'état de la TV renvoyé.
    pub(super) fn remote(&mut self, l: &str) {
        use std::sync::atomic::Ordering::Relaxed;
        IN_REMOTE.store(true, Relaxed);
        self.remote_cmd(l);
        IN_REMOTE.store(false, Relaxed);
        REMOTE_DIRTY.store(false, Relaxed);
    }

    fn remote_cmd(&mut self, l: &str) {
        let f: Vec<&str> = l.split('\t').collect();
        let known = |d: &str| super::profiles(&self.c).iter().any(|x| x == d);
        match f[0] {
            "state" => {}
            "set" if f.len() >= 4 && known(f[1]) => {
                crate::l!("pilotage : réglage {} du profil {}", f[2], f[1]);
                if f[1] == self.c.dev {
                    self.set_pref(f[2], f[3]);
                } else {
                    let pc = super::prof_cfg(&self.c, f[1]);
                    let mut m = prefs_of(&pc.files);
                    m.insert(f[2].to_owned(), f[3].to_owned());
                    let s: String = m.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
                    let _ = std::fs::write(format!("{}/settings.txt", pc.files), s);
                    if !pc.dev.starts_with('g') && !PREF_LOCAL.contains(&f[2]) && m.get("sync").is_none_or(|v| v != "0") {
                        push_prefs(&pc, &m);
                    }
                }
            }
            "act" if f.len() >= 3 && known(f[1]) => {
                let a: u8 = f[2].parse().unwrap_or(0);
                if REMOTE_ACTS.contains(&a) {
                    crate::l!("pilotage : action {a} du profil {}", f[1]);
                    self.remote_act(f[1], a);
                }
            }
            "pin" if f.len() >= 3 && known(f[1]) => {
                let p = f[2];
                if p.is_empty() {
                    super::set_pin(&self.c, f[1], None);
                    self.toast("Code de verrouillage retiré depuis le serveur");
                } else if p.len() == 4 && p.bytes().all(|b| b.is_ascii_digit()) {
                    super::set_pin(&self.c, f[1], Some(p));
                    self.toast("Code de verrouillage défini depuis le serveur");
                }
                self.pinfo.clear();
            }
            "del" if f.len() >= 2 && known(f[1]) => {
                crate::l!("pilotage : profil {} supprimé", f[1]);
                if f[1] == self.c.dev {
                    self.logout();
                } else {
                    self.remove_quiet(f[1]);
                }
            }
            "add" => {
                crate::l!("pilotage : ajout d'un compte");
                self.add_account();
            }
            _ => return,
        }
        self.remote_send();
    }

    /// Profil supprimé à distance (pas le profil en cours) : comme « Supprimer » de « Qui regarde ? », sans
    /// ouvrir cet écran.
    fn remove_quiet(&mut self, dev: &str) {
        let c = self.c.clone();
        let d = dev.to_owned();
        let srv = c.srv.clone();
        thread::spawn(move || {
            let _ = net::http(&srv, &format!("/v1/logout?dev={d}"));
        });
        let pc = super::prof_cfg(&c, dev);
        if dev != c.dev0 {
            let _ = std::fs::remove_dir_all(&pc.files);
        } else {
            for f in ["home.txt", "feed.txt", "subspage.txt", "me.txt", "pos.txt", "search.txt", "lock.txt", "settings.txt"] {
                let _ = std::fs::remove_file(format!("{}/{f}", pc.files));
            }
        }
        let mut v = super::profiles(&c);
        v.retain(|d| d != dev);
        if v.is_empty() {
            v.push(c.dev0.clone());
        }
        super::save_profiles(&c, &v);
        self.pinfo.clear();
        if let Some(p) = self.picker.as_ref() {
            let start = p.2;
            self.open_picker(start);
        }
        self.toast("Compte supprimé de cette TV depuis le serveur");
    }

    /// Action des Paramètres pour un profil (celui en cours ou un autre).
    fn remote_act(&mut self, dev: &str, a: u8) {
        let cur = dev == self.c.dev;
        let pc = if cur { self.c.clone() } else { super::prof_cfg(&self.c, dev) };
        match a {
            9 => {
                let body = sync_body(&if cur { self.prefs.clone() } else { prefs_of(&pc.files) });
                thread::spawn(move || match net::http_post(&pc.srv, &format!("/v1/prefs/backup?dev={}", pc.dev), &body) {
                    Ok(s) => send(Ev::Msg(s.lines().find_map(|l| l.strip_prefix("m ")).unwrap_or("Réglages sauvegardés").to_owned())),
                    Err(e) => send(Ev::Msg(format!("Sauvegarde impossible : {e}"))),
                });
            }
            10 => {
                thread::spawn(move || match q(&pc, "/v1/prefs/restore?x=1") {
                    Ok(s) => {
                        let (t, v) = parse_prefs(&s);
                        if cur {
                            send(Ev::Prefs(pc.dev.clone(), v, t, Some("Réglages restaurés depuis le serveur".into())));
                        } else {
                            let mut m = prefs_of(&pc.files);
                            for (k, x) in v {
                                if !PREF_LOCAL.contains(&k.as_str()) {
                                    m.insert(k, x);
                                }
                            }
                            let s: String = m.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
                            let _ = std::fs::write(format!("{}/settings.txt", pc.files), s);
                            let _ = std::fs::write(format!("{}/sync_ts.txt", pc.files), t.to_string());
                        }
                        send(Ev::Remote("state".into()));
                    }
                    Err(e) => send(Ev::Msg(format!("Restauration impossible : {e}"))),
                });
            }
            2 => {
                if cur {
                    self.pos.clear();
                    self.pos_loaded = true;
                }
                let _ = std::fs::remove_file(format!("{}/pos.txt", pc.files));
            }
            7 => {
                if cur {
                    self.web_forget();
                } else {
                    thread::spawn(move || {
                        let _ = q(&pc, "/v1/web/forget?x=1");
                    });
                }
            }
            5 => {
                self.cast_code = None;
                crate::cast::forget();
            }
            1 => {
                if cur {
                    self.logout();
                } else {
                    self.remove_quiet(dev);
                }
            }
            _ => {}
        }
    }

    /// Écran d'ajout de compte ou de liaison changé (nouveau code, étape suivante, fermé) : le panneau suit.
    pub(super) fn pair_sync(&mut self) {
        let sig = match (&self.login, self.link_scr, &self.web_link) {
            (Some((c, _)), _, _) => format!("1{c}"),
            (None, true, Some((_, c))) => format!("2{c}"),
            (None, true, None) => "2".into(),
            _ => String::new(),
        };
        if sig != self.pair_sig {
            self.pair_sig = sig;
            self.remote_send();
        }
    }

    /// État de la TV pour le panneau : schéma des Paramètres, profils et leurs réglages, écran d'ajout de compte.
    pub(super) fn remote_send(&self) {
        let mut o = String::with_capacity(48 << 10);
        o.push_str(&format!("{{\"ver\":{},\"srv\":{},\"cur\":{}", js(option_env!("UT_VN").unwrap_or(env!("CARGO_PKG_VERSION"))), js(&net::srv_show(&self.c.srv)), js(&self.c.dev)));
        if let Some((code, url)) = &self.login {
            o.push_str(&format!(",\"login\":{{\"code\":{},\"url\":{}}}", js(code), js(url)));
        }
        // liaison de la session web (étape 2 après l'ajout, ou Paramètres) : adresse de la page et code
        if let (true, Some((u, code))) = (self.link_scr, &self.web_link) {
            o.push_str(&format!(",\"link\":{{\"code\":{},\"url\":{},\"step\":{}}}", js(code), js(u.lines().next().unwrap_or("")), self.link_step));
        }
        // schéma : catégories, choix, actions possibles à distance, éditeurs particuliers
        o.push_str(",\"schema\":[");
        let mut first_cat = true;
        let mut first_item = true;
        for e in SETTINGS {
            let item = match e {
                SetE::Cat { name, desc, .. } => {
                    if !first_cat {
                        o.push_str("]}");
                        o.push(',');
                    }
                    first_cat = false;
                    first_item = true;
                    o.push_str(&format!("{{\"cat\":{},\"desc\":{},\"items\":[", js(name), js(desc)));
                    continue;
                }
                SetE::Choice { key, title, desc, opts, .. } => format!(
                    "{{\"t\":\"c\",\"key\":{},\"title\":{},\"desc\":{},\"local\":{},\"opts\":[{}]}}",
                    js(key),
                    js(title),
                    js(desc),
                    PREF_LOCAL.contains(key),
                    opts.iter().map(|(l, v)| format!("[{},{}]", js(&opt_label(key, l, v)), js(v))).collect::<Vec<_>>().join(",")
                ),
                SetE::Action { id, title, desc, button, .. } if REMOTE_ACTS.contains(id) => format!("{{\"t\":\"a\",\"id\":{id},\"title\":{},\"desc\":{},\"button\":{}}}", js(title), js(desc), js(button)),
                SetE::Sections => "{\"t\":\"sections\",\"title\":\"Sections du menu\"}".to_owned(),
                SetE::Sponsor => "{\"t\":\"sponsor\",\"title\":\"Passages SponsorBlock\"}".to_owned(),
                SetE::SbFull => "{\"t\":\"sbfull\",\"title\":\"Vidéo entière\"}".to_owned(),
                SetE::Block => "{\"t\":\"block\",\"title\":\"Liste noire\"}".to_owned(),
                _ => continue,
            };
            if !first_item {
                o.push(',');
            }
            first_item = false;
            o.push_str(&item);
        }
        if !first_cat {
            o.push_str("]}");
        }
        o.push(']');
        // listes des éditeurs particuliers
        let sec = super::SEC_KEYS.iter().enumerate().map(|(i, k)| format!("[{},{}]", js(k), js(super::RAIL[i].0))).collect::<Vec<_>>().join(",");
        let sbc = SB_CATS.iter().map(|c| format!("[{},{}]", js(c.0), js(c.1))).collect::<Vec<_>>().join(",");
        let sba = SB_ACTS.iter().map(|a| js(a)).collect::<Vec<_>>().join(",");
        let svc = SBV_CATS.iter().map(|c| format!("[{},{}]", js(c.0), js(c.1))).collect::<Vec<_>>().join(",");
        let svp = SBV_PLACES.iter().map(|c| format!("[{},{}]", js(c.0), js(c.1))).collect::<Vec<_>>().join(",");
        o.push_str(&format!(",\"lists\":{{\"sections\":[{sec}],\"sb_cats\":[{sbc}],\"sb_acts\":[{sba}],\"sbv_cats\":[{svc}],\"sbv_places\":[{svp}]}}"));
        // profils
        o.push_str(",\"profiles\":[");
        let hx = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        for (n, d) in super::profiles(&self.c).iter().enumerate() {
            let cur = *d == self.c.dev;
            let pc = super::prof_cfg(&self.c, d);
            let p = if cur { self.prefs.clone() } else { prefs_of(&pc.files) };
            let (ch, name, handle, mail) = super::prof_info(&self.c, d).unwrap_or_default();
            let mut kv: Vec<_> = p.iter().collect();
            kv.sort();
            let prefs = kv.iter().map(|(k, v)| format!("{}:{}", js(k), js(v))).collect::<Vec<_>>().join(",");
            let sb = SB_CATS
                .iter()
                .map(|c| {
                    let (v, a, col) = sb_cfg_in(&p, c.0);
                    format!("{}:[{},{a},\"{:02x}{:02x}{:02x}\"]", js(c.0), v, hx(col[0]), hx(col[1]), hx(col[2]))
                })
                .collect::<Vec<_>>()
                .join(",");
            let sbv = SBV_CATS
                .iter()
                .map(|c| {
                    let (l, pl) = sbv_in(&p, c.0);
                    format!("{}:[{l},[{}]]", js(c.0), pl.iter().map(|x| js(x)).collect::<Vec<_>>().join(","))
                })
                .collect::<Vec<_>>()
                .join(",");
            if n > 0 {
                o.push(',');
            }
            o.push_str(&format!(
                "{{\"dev\":{},\"cur\":{cur},\"guest\":{},\"name\":{},\"handle\":{},\"mail\":{},\"chan\":{},\"locked\":{},\"prefs\":{{{prefs}}},\"sb\":{{{sb}}},\"sbv\":{{{sbv}}}}}",
                js(d),
                d.starts_with('g'),
                js(&name),
                js(&handle),
                js(&mail),
                js(&ch),
                super::prof_locked(&self.c, d)
            ));
        }
        o.push_str("]}");
        // un seul fil d'envoi, qui n'envoie que le dernier état : des envois rapprochés (étape 1, 2, fin de l'ajout)
        // ne peuvent plus arriver dans le désordre (l'étape 1 restait affichée dans le panneau)
        type Slot = (std::sync::Mutex<Option<(String, String)>>, std::sync::Condvar);
        static RS: std::sync::OnceLock<std::sync::Arc<Slot>> = std::sync::OnceLock::new();
        let slot = RS.get_or_init(|| {
            let a: std::sync::Arc<Slot> = Default::default();
            let b = a.clone();
            thread::spawn(move || loop {
                let (srv, body) = {
                    let mut g = b.0.lock().unwrap();
                    loop {
                        if let Some(x) = g.take() {
                            break x;
                        }
                        g = b.1.wait(g).unwrap();
                    }
                };
                if let Err(e) = net::http_post(&srv, "/v1/tv/state?x=1", &body) {
                    crate::l!("pilotage : état non envoyé ({e})");
                }
            });
            a
        });
        *slot.0.lock().unwrap() = Some((self.c.srv.clone(), o));
        slot.1.notify_one();
    }
}
