//! Interface TV, mise en page calquée sur l'appli YouTube pour Android TV (sans ses logos ni éléments de marque) :
//! menu d'icônes à gauche, barre de recherche, rangées titrées de grandes cartes 16:9, lecteur avec commandes.
//! Un thread « ui » possède le contexte GL ; réseau et miniatures lui parlent par messages.
//! On ne redessine que si l'écran change ; pendant la lecture, seule la barre de commandes est dessinée.
use crate::gl::{Gl, Rgba};
use crate::{ms, net};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU8};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub enum Ev {
    Surf(usize, i32, i32),
    Gone(Sender<()>),
    Key(i32),
    Subs(Vec<Item>, bool),
    Home(Vec<Row>, bool),
    HomeErr(String),
    Login(String, String),
    Thumb(String, i32, i32, Vec<u8>),
    Resolved(String, i64, String, String, bool),
    Stopped,
    Err(String),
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
}

#[derive(Clone)]
pub struct Row {
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Clone)]
pub struct Cfg {
    pub files: String,
    pub srv: String,
    pub dev: String,
    pub auto: Option<String>,
    pub caps: String,
}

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

pub fn start(c: Cfg) {
    if TX.get().is_some() {
        return;
    }
    let (tx, rx) = channel();
    let _ = TX.set(Mutex::new(tx));
    let c2 = c.clone();
    thread::Builder::new().name("ui".into()).spawn(move || run(c, rx)).unwrap();
    thread::Builder::new().name("boot".into()).spawn(move || boot(c2)).unwrap();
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
        _ => format!("il y a {} mois", d / 2_592_000),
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
            Some(Item { id: id.into(), ts, ch: ch.into(), meta: format!("{} • {}", views(vw), age(ts)), title: f.next().unwrap_or("").into(), ..Default::default() })
        })
        .collect()
}

fn parse_home(s: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for l in s.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        match f.first() {
            Some(&"s") => rows.push(Row { title: f.get(1).unwrap_or(&"").to_string(), items: vec![] }),
            Some(&"h") if f.len() >= 7 => {
                if let Some(r) = rows.last_mut() {
                    r.items.push(Item { id: f[1].into(), dur: f[2].into(), live: f[3] == "1", ch: f[4].into(), meta: f[5].into(), title: f[6].into(), ts: 0 });
                }
            }
            _ => {}
        }
    }
    rows.retain(|r| !r.items.is_empty());
    rows
}

/// Abonnements regroupés par ancienneté, en rangées comme l'appli TV.
fn subs_rows(v: &[Item]) -> Vec<Row> {
    let now = now_unix();
    let mut rows: Vec<Row> = ["Aujourd'hui", "Hier", "Cette semaine", "Plus ancien"].iter().map(|t| Row { title: t.to_string(), items: vec![] }).collect();
    for it in v {
        let d = now - it.ts;
        let k = if d < 86400 { 0 } else if d < 2 * 86400 { 1 } else if d < 7 * 86400 { 2 } else { 3 };
        rows[k].items.push(it.clone());
    }
    rows.retain(|r| !r.items.is_empty());
    rows
}

/// Caches disque (affichage immédiat), connexion, puis rafraîchissements depuis le serveur.
fn boot(c: Cfg) {
    let (fs, fh) = (format!("{}/feed.txt", c.files), format!("{}/home.txt", c.files));
    if let Ok(s) = std::fs::read_to_string(&fh) {
        send(Ev::Home(parse_home(&s), false));
    }
    if let Ok(s) = std::fs::read_to_string(&fs) {
        let v = parse_subs(&s);
        crate::l!("fil en cache disque : {} vidéos ({} ms)", v.len(), ms());
        send(Ev::Subs(v, false));
    }
    let st = |p: &str| net::http(&c.srv, &format!("{p}?dev={}", c.dev)).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    loop {
        match st("/v1/login/status") {
            Some(s) if s.starts_with("s ok") => break,
            Some(s) if s.starts_with("s pending") => {
                let _ = std::fs::remove_file(&fs);
                let _ = std::fs::remove_file(&fh);
                let mut w = s.split_whitespace().skip(2);
                if let (Some(code), Some(url)) = (w.next(), w.next()) {
                    send(Ev::Login(code.into(), url.into()));
                }
            }
            Some(_) => {
                let _ = std::fs::remove_file(&fs);
                let _ = std::fs::remove_file(&fh);
                if let Some(s) = st("/v1/login/start") {
                    let g = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_owned();
                    send(Ev::Login(g("c "), g("u ")));
                }
            }
            None => send(Ev::Err(format!("serveur {} injoignable", c.srv))),
        }
        thread::sleep(Duration::from_secs(3));
    }
    loop {
        match net::http(&c.srv, &format!("/v1/home?dev={}", c.dev)) {
            Ok(b) => {
                let s = String::from_utf8_lossy(&b);
                let _ = std::fs::write(&fh, s.as_bytes());
                send(Ev::Home(parse_home(&s), true));
            }
            Err(e) => send(Ev::HomeErr(e)),
        }
        if let Ok(b) = net::http(&c.srv, &format!("/v1/subs?dev={}&n=200", c.dev)) {
            let s = String::from_utf8_lossy(&b);
            if s.starts_with('f') {
                let _ = std::fs::write(&fs, s.as_bytes());
                send(Ev::Subs(parse_subs(&s), true));
            }
        }
        thread::sleep(Duration::from_secs(300));
    }
}

/// Miniatures 640x360 (le serveur réduit hq720) décodées en RVB hors du thread UI.
fn thumbs(srv: String, rx: Arc<Mutex<Receiver<String>>>) {
    loop {
        let Ok(id) = rx.lock().unwrap().recv() else { return };
        let Ok(b) = net::http(&srv, &format!("/v1/thumb?id={id}&w=640")) else { continue };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { continue };
        let Some(i) = d.info() else { continue };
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
const RAD: f32 = 18.0;

const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const BLACK: Rgba = [0.0, 0.0, 0.0, 1.0];
const TXT: Rgba = [0.67, 0.67, 0.67, 1.0];
const DIM: Rgba = [0.6, 0.6, 0.6, 1.0];
const BG: Rgba = [0.059, 0.059, 0.059, 1.0];
const CARD: Rgba = [0.15, 0.15, 0.15, 1.0];
const CHIP: Rgba = [0.12, 0.12, 0.12, 1.0];
const RED: Rgba = [0.8, 0.0, 0.0, 1.0];

const RAIL: [(&str, f32); 4] = [("Rechercher", 234.0), ("Accueil", 312.0), ("Abonnements", 390.0), ("Paramètres", 984.0)];

struct Playing {
    title: String,
    meta: String,
    dur: i64,
    live: bool,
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
    tex: HashMap<String, u32>,
    want: HashSet<String>,
    res: HashMap<String, (i64, String, String, Instant)>,
    asked: HashSet<String>,
    focus_at: Instant,
    playing: Option<Playing>,
    paused: bool,
    ov_until: Instant,
    seek: Option<(i64, Instant)>,
    pending_play: Option<String>,
    drawn_once: bool,
    ov_drawn: bool,
}

impl St {
    fn rows(&self) -> &[Row] {
        if self.tab == 0 && !self.home.is_empty() { &self.home } else { &self.subs }
    }
    fn cur(&self) -> Option<&Item> {
        let rows = self.rows();
        rows.get(self.r).and_then(|r| r.items.get(*self.cols.get(self.r).unwrap_or(&0)))
    }
    fn reset_focus(&mut self) {
        self.r = 0;
        self.cols = vec![0; self.rows().len()];
        self.focus_at = Instant::now();
    }
    fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    fn sync_back(&self) {
        let exits = self.playing.is_none() && (self.rows().is_empty() || self.rail);
        BACK_EXITS.store(exits, Relaxed);
        SCREEN.store(if self.playing.is_some() { 2 } else if self.rows().is_empty() { 0 } else { 1 }, Relaxed);
    }
    fn ov_visible(&self) -> bool {
        self.paused || self.seek.is_some() || self.ov_until > Instant::now()
    }

    fn start_play(&mut self, id: &str, dur: i64, v: String, a: String) {
        let it = self.rows().iter().flat_map(|r| r.items.iter()).find(|x| x.id == id).cloned().unwrap_or_default();
        crate::play_urls(v, a);
        let meta = [it.ch, it.meta].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" • ");
        self.playing = Some(Playing { title: it.title, meta, dur, live: it.live || dur == 0 });
        self.paused = false;
        self.seek = None;
        self.ov_until = Instant::now() + Duration::from_secs(3);
    }

    fn play(&mut self, id: String) {
        if let Some((d, v, a, t)) = self.res.get(&id).cloned() {
            if t.elapsed() < Duration::from_secs(5 * 3600) {
                crate::l!("lecture {id} (URL déjà résolues)");
                self.start_play(&id, d, v, a);
                return;
            }
        }
        self.pending_play = Some(id.clone());
        self.resolve(id, true);
    }

    fn resolve(&mut self, id: String, go: bool) {
        if !go && !self.asked.insert(id.clone()) {
            return;
        }
        let (srv, dev, caps) = (self.c.srv.clone(), self.c.dev.clone(), self.c.caps.clone());
        thread::spawn(move || match net::resolve(&srv, &id, &dev, &caps) {
            Ok((_, d, v, a)) => send(Ev::Resolved(id, d, v, a, go)),
            Err(e) if go => send(Ev::Err(format!("Lecture impossible : {e}"))),
            Err(_) => {}
        });
    }

    fn key_play(&mut self, k: i32) -> bool {
        let now = Instant::now();
        let live = self.playing.as_ref().is_some_and(|p| p.live);
        match k {
            4 | 111 => {
                if self.ov_visible() && !self.paused {
                    self.ov_until = now;
                    self.seek = None;
                } else {
                    crate::play_stop();
                    self.playing = None;
                    self.paused = false;
                }
            }
            23 | 66 | 96 | 85 | 126 | 127 => {
                self.paused = crate::play_pause();
                self.ov_until = now + Duration::from_secs(4);
            }
            21 | 22 | 89 | 90 => {
                if live {
                    self.toast("Direct : recherche indisponible");
                } else {
                    // appuis cumulés, recherche lancée 600 ms après le dernier (comme l'appli TV)
                    let base = self.seek.map(|s| s.0).or_else(crate::play_pos_ms).unwrap_or(0);
                    crate::l!("recherche : base {base} ms (en attente {:?}, position {:?})", self.seek.map(|s| s.0), crate::play_pos_ms());
                    let d = if k == 21 || k == 89 { -10_000 } else { 10_000 };
                    let dur = self.playing.as_ref().map_or(i64::MAX, |p| p.dur.max(2000));
                    self.seek = Some(((base + d).clamp(0, dur - 1000), now));
                }
                self.ov_until = now + Duration::from_secs(4);
            }
            _ => self.ov_until = now + Duration::from_secs(4),
        }
        true
    }

    fn key(&mut self, k: i32) -> bool {
        if self.playing.is_some() {
            return self.key_play(k);
        }
        let n = self.rows().len();
        if n == 0 {
            return false;
        }
        if self.rail {
            match k {
                19 => self.ri = self.ri.saturating_sub(1),
                20 => self.ri = (self.ri + 1).min(RAIL.len() - 1),
                22 | 4 | 111 => self.rail = false,
                23 | 66 | 96 => match self.ri {
                    1 | 2 => {
                        self.tab = self.ri - 1;
                        self.rail = false;
                        self.reset_focus();
                    }
                    _ => self.toast("Bientôt disponible"),
                },
                _ => return false,
            }
            return true;
        }
        let c = self.cols.get(self.r).copied().unwrap_or(0);
        let len = self.rows()[self.r].items.len();
        match k {
            19 if self.r > 0 => self.r -= 1,
            20 if self.r + 1 < n => self.r += 1,
            21 if c > 0 => self.cols[self.r] = c - 1,
            21 | 4 | 111 => {
                self.rail = true;
                self.ri = self.tab + 1;
            }
            22 if c + 1 < len => self.cols[self.r] = c + 1,
            23 | 66 | 96 | 85 | 126 => {
                if let Some(id) = self.cur().map(|x| x.id.clone()) {
                    self.play(id);
                }
            }
            _ => return false,
        }
        self.focus_at = Instant::now();
        true
    }

    fn sync_thumbs(&mut self, gl: &Gl, tx: &Sender<String>) {
        let rows = self.rows();
        let mut need: Vec<String> = Vec::new();
        let mut keep: HashSet<String> = HashSet::new();
        for k in self.r.saturating_sub(1)..(self.r + 3).min(rows.len()) {
            let c = self.cols.get(k).copied().unwrap_or(0);
            let it = &rows[k].items;
            for j in c.saturating_sub(2)..(c + 5).min(it.len()) {
                keep.insert(it[j].id.clone());
                // d'abord ce qui est à l'écran
                if (k == self.r || k == self.r + 1) && j >= c && j < c + 3 {
                    need.insert(0, it[j].id.clone());
                } else {
                    need.push(it[j].id.clone());
                }
            }
        }
        for id in need {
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
    fn icon(gl: &mut Gl, i: usize, cx: f32, cy: f32, c: Rgba, bg: Rgba) {
        match i {
            0 => {
                gl.ring(cx - 17.0, cy - 17.0, 28.0, 28.0, 14.0, 3.5, c);
                gl.line((cx + 6.0, cy + 6.0), (cx + 15.0, cy + 15.0), 4.0, c);
            }
            1 => {
                gl.tri((cx - 17.0, cy - 1.0), (cx, cy - 16.0), (cx + 17.0, cy - 1.0), c);
                gl.rect(cx - 12.0, cy - 2.0, 24.0, 17.0, c);
                gl.rect(cx - 4.0, cy + 5.0, 8.0, 10.0, bg);
            }
            2 => {
                gl.rect(cx - 12.0, cy - 17.0, 24.0, 3.0, c);
                gl.ring(cx - 16.0, cy - 11.0, 32.0, 26.0, 4.0, 3.0, c);
                gl.tri((cx - 4.0, cy - 5.0), (cx - 4.0, cy + 9.0), (cx + 7.0, cy + 2.0), c);
            }
            _ => {
                for a in 0..8 {
                    let t = a as f32 * std::f32::consts::PI / 4.0;
                    gl.line((cx + 12.0 * t.cos(), cy + 12.0 * t.sin()), (cx + 18.0 * t.cos(), cy + 18.0 * t.sin()), 6.0, c);
                }
                gl.ring(cx - 14.0, cy - 14.0, 28.0, 28.0, 14.0, 5.0, c);
            }
        }
    }

    fn draw_login(&self, gl: &mut Gl) {
        let (code, url) = self.login.clone().unwrap_or_default();
        gl.grad(0.0, 0.0, gl.w, gl.h, [0.06, 0.04, 0.08, 1.0], [0.13, 0.04, 0.12, 1.0]);
        gl.text("Ultimate Smart Tube", 145.0, 160.0, 40, 1, WHITE, 800.0);
        gl.text_wrap("Connectez votre compte YouTube", 145.0, 270.0, 76.0, 62, 1, WHITE, 680.0, 2);
        gl.text_wrap(
            "Vos recommandations, vos abonnements et vos directs, sur cette TV. Chaque TV peut utiliser son propre compte.",
            145.0,
            440.0,
            44.0,
            30,
            0,
            [0.85, 0.85, 0.85, 1.0],
            660.0,
            4,
        );
        gl.rrect(1000.0, 170.0, 760.0, 740.0, 32.0, [1.0, 1.0, 1.0, 0.07]);
        let cx = 1380.0;
        let center = |gl: &mut Gl, s: &str, y: f32, px: u16, f: u8, c: Rgba| {
            let w = gl.measure(s, px, f);
            gl.text(s, cx - w / 2.0, y, px, f, c, 720.0);
        };
        let short = url.trim_start_matches("https://").trim_start_matches("www.").to_owned();
        center(gl, "Sur votre téléphone ou ordinateur, accédez à", 360.0, 30, 0, [0.9, 0.9, 0.9, 1.0]);
        center(gl, &short, 450.0, 54, 1, WHITE);
        center(gl, "et saisissez le code", 600.0, 30, 0, [0.9, 0.9, 0.9, 1.0]);
        center(gl, if code.is_empty() { "…" } else { &code }, 720.0, 88, 1, WHITE);
        gl.present(BG);
    }

    fn draw_card(&self, gl: &mut Gl, it: &Item, x: f32, y: f32, foc: bool) {
        match self.tex.get(&it.id) {
            Some(&t) => gl.rimage(t, x, y, CW, CH, RAD, 1.0),
            None => gl.rrect(x, y, CW, CH, RAD, CARD),
        }
        if foc {
            gl.ring(x - 8.0, y - 8.0, CW + 16.0, CH + 16.0, RAD + 6.0, 6.0, WHITE);
        }
        if it.live {
            let w = gl.measure("EN DIRECT", 22, 1) + 20.0;
            gl.rrect(x + CW - w - 16.0, y + CH - 52.0, w, 36.0, 6.0, RED);
            gl.text("EN DIRECT", x + CW - w - 6.0, y + CH - 26.0, 22, 1, WHITE, w);
        } else if !it.dur.is_empty() {
            let w = gl.measure(&it.dur, 26, 1) + 20.0;
            gl.rrect(x + CW - w - 16.0, y + CH - 54.0, w, 40.0, 8.0, [0.0, 0.0, 0.0, 0.8]);
            gl.text(&it.dur, x + CW - w - 6.0, y + CH - 24.0, 26, 1, WHITE, w);
        }
        let col = if foc { WHITE } else { TXT };
        gl.text_wrap(&it.title, x, y + CH + 61.0, 48.0, 36, 1, col, CW, 2);
        gl.text(&it.ch, x, y + CH + 152.0, 28, 0, DIM, CW);
        gl.text(&it.meta, x, y + CH + 190.0, 28, 0, DIM, CW);
    }

    fn draw_browse(&self, gl: &mut Gl) {
        let rows = self.rows();
        // rangées : la rangée sélectionnée est toujours en haut, chaque rangée garde sa carte sélectionnée à gauche
        for k in self.r..(self.r + 2).min(rows.len()) {
            let ty = TY + (k - self.r) as f32 * PITCH;
            let foc_row = k == self.r && !self.rail;
            gl.text(&rows[k].title, X0, ty, 30, 1, if foc_row { WHITE } else { [0.85, 0.85, 0.85, 1.0] }, 1600.0);
            let c = self.cols.get(k).copied().unwrap_or(0);
            for (n, j) in (c..(c + 3).min(rows[k].items.len())).enumerate() {
                let x = X0 + n as f32 * (CW + GAP);
                self.draw_card(gl, &rows[k].items[j], x, ty + 37.0, foc_row && j == c);
            }
        }
        // bandeau du haut : fond, micro, recherche
        gl.rect(0.0, 0.0, gl.w, 160.0, BG);
        gl.circle(192.0, 102.0, 36.0, CHIP);
        gl.rrect(186.0, 84.0, 12.0, 24.0, 6.0, [0.8, 0.8, 0.8, 1.0]);
        gl.line((192.0, 110.0), (192.0, 120.0), 3.0, [0.8, 0.8, 0.8, 1.0]);
        gl.rrect(246.0, 66.0, 630.0, 72.0, 36.0, CHIP);
        gl.text("Rechercher", 278.0, 114.0, 34, 1, [0.55, 0.55, 0.55, 1.0], 560.0);
        if let Some(e) = &self.home_err {
            if self.tab == 0 {
                gl.text(e, 940.0, 112.0, 22, 0, [0.9, 0.5, 0.4, 1.0], 900.0);
            }
        }
        // menu de gauche (replié : icônes ; sélectionné : déplié avec libellés)
        gl.rect(0.0, 0.0, if self.rail { 510.0 } else { 140.0 }, gl.h, BG);
        if self.rail {
            gl.rect(510.0, 0.0, gl.w - 510.0, gl.h, [0.0, 0.0, 0.0, 0.55]);
        }
        gl.circle(78.0, 102.0, 27.0, [0.25, 0.25, 0.55, 1.0]);
        gl.text("U", 69.0, 113.0, 28, 1, WHITE, 40.0);
        for (i, (label, y)) in RAIL.iter().enumerate() {
            let active = (i == 1 && self.tab == 0) || (i == 2 && self.tab == 1);
            let sel = self.rail && i == self.ri;
            if sel {
                gl.rrect(33.0, y - 39.0, 444.0, 78.0, 16.0, WHITE);
            }
            let c = if sel { BLACK } else if active { WHITE } else { [0.75, 0.75, 0.75, 1.0] };
            Self::icon(gl, i, 78.0, *y, c, if sel { WHITE } else { BG });
            if self.rail {
                gl.text(label, 123.0, y + 11.0, 32, 1, c, 340.0);
            }
        }
        if self.rail {
            gl.rect(33.0, 466.0, 444.0, 3.0, [0.25, 0.25, 0.25, 1.0]);
        }
        if let Some((t, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(3) {
                let tw = gl.measure(t, 26, 0) + 48.0;
                gl.rrect(960.0 - tw / 2.0, 980.0, tw, 56.0, 28.0, [0.2, 0.2, 0.2, 0.95]);
                gl.text(t, 984.0 - tw / 2.0, 1017.0, 26, 0, WHITE, tw);
            }
        }
        gl.present(BG);
    }

    fn draw_overlay(&mut self, gl: &mut Gl) {
        let Some(p) = &self.playing else { return };
        if !self.ov_visible() {
            gl.present([0.0; 4]);
            self.ov_drawn = false;
            return;
        }
        let (w, h) = (gl.w, gl.h);
        gl.grad(0.0, 0.0, w, 330.0, [0.0, 0.0, 0.0, 0.8], [0.0, 0.0, 0.0, 0.0]);
        gl.grad(0.0, 540.0, w, h - 540.0, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.88]);
        gl.text_wrap(&p.title, 96.0, 140.0, 58.0, 44, 1, WHITE, 1150.0, 2);
        gl.text(&p.meta, 96.0, 250.0, 28, 0, [0.85, 0.85, 0.85, 1.0], 1300.0);
        if p.live {
            let bw = gl.measure("EN DIRECT", 24, 1) + 28.0;
            gl.rrect(96.0, 668.0, bw, 40.0, 8.0, RED);
            gl.text("EN DIRECT", 110.0, 697.0, 24, 1, WHITE, bw);
        } else {
            let pos = self.seek.map(|s| s.0).or_else(crate::play_pos_ms).unwrap_or(0);
            let f = (pos as f32 / p.dur.max(1) as f32).clamp(0.0, 1.0);
            gl.text(&hms(pos), 96.0, 690.0, 24, 0, WHITE, 300.0);
            let d = hms(p.dur);
            let dw = gl.measure(&d, 24, 0);
            gl.text(&d, 1824.0 - dw, 690.0, 24, 0, WHITE, 300.0);
            gl.rrect(96.0, 711.0, 1728.0, 6.0, 3.0, [1.0, 1.0, 1.0, 0.3]);
            gl.rrect(96.0, 711.0, (1728.0 * f).max(6.0), 6.0, 3.0, WHITE);
            gl.circle(96.0 + 1728.0 * f, 714.0, 11.0, WHITE);
        }
        // boutons : reculer 10 s, lecture/pause, avancer 10 s
        let (cx, cy) = (960.0, 790.0);
        for (dx, back) in [(-102.0f32, true), (102.0, false)] {
            let x = cx + dx;
            gl.circle(x, cy, 36.0, [1.0, 1.0, 1.0, 0.16]);
            let s = if back { -1.0 } else { 1.0 };
            gl.tri((x - 9.0 * s, cy - 12.0), (x - 9.0 * s, cy + 12.0), (x + 7.0 * s, cy), WHITE);
            gl.rect(if back { x - 13.0 } else { x + 9.0 }, cy - 12.0, 4.0, 24.0, WHITE);
        }
        gl.circle(cx, cy, 48.0, WHITE);
        if self.paused {
            gl.tri((cx - 11.0, cy - 17.0), (cx - 11.0, cy + 17.0), (cx + 17.0, cy), BLACK);
        } else {
            gl.rect(cx - 14.0, cy - 16.0, 9.0, 32.0, BLACK);
            gl.rect(cx + 5.0, cy - 16.0, 9.0, 32.0, BLACK);
        }
        if let Some((t, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(3) {
                let tw = gl.measure(t, 26, 0) + 48.0;
                gl.rrect(960.0 - tw / 2.0, 900.0, tw, 56.0, 28.0, [0.2, 0.2, 0.2, 0.95]);
                gl.text(t, 984.0 - tw / 2.0, 937.0, 26, 0, WHITE, tw);
            }
        }
        gl.present([0.0; 4]);
        self.ov_drawn = true;
    }

    fn draw(&mut self, gl: &mut Gl) {
        if self.playing.is_some() {
            return self.draw_overlay(gl);
        }
        if self.rows().is_empty() {
            if self.login.is_some() {
                return self.draw_login(gl);
            }
            let s = self.toast.as_ref().map(|t| t.0.clone()).unwrap_or_else(|| "Chargement…".into());
            let w = gl.measure(&s, 32, 0);
            gl.text(&s, gl.w / 2.0 - w / 2.0, gl.h / 2.0, 32, 0, TXT, gl.w);
            gl.present(BG);
            return;
        }
        self.draw_browse(gl);
    }
}

fn run(c: Cfg, rx: Receiver<Ev>) {
    let (ttx, trx) = channel::<String>();
    let trx = Arc::new(Mutex::new(trx));
    for i in 0..3 {
        let (s, r) = (c.srv.clone(), trx.clone());
        thread::Builder::new().name(format!("thumb{i}")).spawn(move || thumbs(s, r)).unwrap();
    }
    let now = Instant::now();
    let mut st = St {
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
        tex: HashMap::new(),
        want: HashSet::new(),
        res: HashMap::new(),
        asked: HashSet::new(),
        focus_at: now,
        playing: None,
        paused: false,
        ov_until: now,
        seek: None,
        pending_play: None,
        drawn_once: false,
        ov_drawn: false,
    };
    let mut auto = c.auto.clone();
    let mut gl: Option<Gl> = None;
    let mut win = 0usize;
    let mut dirty = true;
    loop {
        // réveils : préchargement au focus (300 ms), commandes du lecteur (temps qui défile), recherche différée
        let wait = if st.playing.is_some() {
            if st.ov_visible() || st.ov_drawn { Duration::from_millis(250) } else { Duration::from_secs(1) }
        } else if st.rows().is_empty() {
            Duration::from_secs(1)
        } else {
            Duration::from_millis(300).saturating_sub(st.focus_at.elapsed()).max(Duration::from_millis(20)).min(Duration::from_secs(1))
        };
        let first = match rx.recv_timeout(wait) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if first.is_none() && (st.playing.is_some() && (st.ov_visible() || st.ov_drawn)) {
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
                    let _ = ack.send(());
                }
                Ev::Key(k) => dirty |= st.key(k),
                Ev::Subs(v, net) => {
                    let keep = st.tab == 1 || st.home.is_empty();
                    let fid = if keep { st.cur().map(|x| x.id.clone()) } else { None };
                    st.subs = subs_rows(&v);
                    if net {
                        st.login = None;
                    }
                    if keep {
                        st.reset_focus();
                        if let Some(f) = fid {
                            for (k, r) in st.subs.iter().enumerate() {
                                if let Some(j) = r.items.iter().position(|x| x.id == f) {
                                    st.r = k;
                                    st.cols[k] = j;
                                }
                            }
                        }
                    }
                    dirty = true;
                }
                Ev::Home(rows, net) => {
                    let first_home = st.home.is_empty();
                    st.home = rows;
                    if net {
                        st.home_err = None;
                        st.login = None;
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
                    st.login = Some((code, url));
                    dirty = true;
                }
                Ev::Thumb(id, w, h, px) => {
                    st.want.remove(&id);
                    if let Some(g) = gl.as_ref() {
                        if !st.tex.contains_key(&id) {
                            st.tex.insert(id, g.tex_rgb(w, h, &px));
                            dirty |= st.playing.is_none();
                        }
                    }
                }
                Ev::Resolved(id, d, v, a, go) => {
                    st.res.insert(id.clone(), (d, v.clone(), a.clone(), Instant::now()));
                    if go && st.pending_play.as_deref() == Some(id.as_str()) {
                        st.pending_play = None;
                        crate::l!("lecture {id} (résolue à la demande)");
                        st.start_play(&id, d, v, a);
                        dirty = true;
                    }
                }
                Ev::Stopped => {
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
        // recherche différée : on regroupe les appuis successifs
        if let Some((t, at)) = st.seek {
            if at.elapsed() >= Duration::from_millis(600) {
                st.seek = None;
                if !crate::play_seek(t) {
                    st.toast("Recherche impossible sur cette vidéo");
                }
                st.paused = false;
                st.ov_until = Instant::now() + Duration::from_secs(3);
                dirty = true;
            }
        }
        if st.toast.as_ref().is_some_and(|t| t.1.elapsed() > Duration::from_secs(3)) {
            st.toast = None;
            dirty = true;
        }
        if let Some(id) = auto.take_if(|_| crate::vwin_ready()) {
            st.play(id);
            dirty = true;
        }
        // préchargement : focus immobile depuis 300 ms -> URL résolues avant le clic
        if st.playing.is_none() && !st.rail && st.focus_at.elapsed() >= Duration::from_millis(300) {
            if let Some(id) = st.cur().map(|x| x.id.clone()) {
                if !st.res.contains_key(&id) {
                    st.resolve(id, false);
                }
            }
        }
        st.sync_back();
        if let Some(g) = gl.as_mut() {
            if st.playing.is_none() {
                st.sync_thumbs(g, &ttx);
            }
            if dirty {
                st.draw(g);
                dirty = false;
                if !st.drawn_once && !st.rows().is_empty() {
                    st.drawn_once = true;
                    crate::l!("PREMIÈRE GRILLE AFFICHÉE {} ms", ms());
                }
            }
        }
    }
}
