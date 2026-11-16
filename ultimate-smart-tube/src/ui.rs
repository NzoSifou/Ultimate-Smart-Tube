//! Interface TV : connexion par code, grille du fil d'abonnements, lecture.
//! Un thread « ui » possède le contexte GL ; tout le reste (réseau, miniatures) lui parle par messages.
//! On ne redessine que si quelque chose a changé ; pendant la lecture, la surface reste transparente et inerte.
use crate::gl::{Gl, Rgba};
use crate::{ms, net};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicU8;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub enum Ev {
    Surf(usize, i32, i32),
    Gone(Sender<()>),
    Key(i32),
    Feed(Vec<Item>, bool),
    Login(String, String),
    Thumb(String, i32, i32, Vec<u8>),
    Resolved(String, String, String, bool),
    Stopped,
    Err(String),
}

#[derive(Clone)]
pub struct Item {
    pub id: String,
    pub ts: i64,
    pub views: u64,
    pub ch: String,
    pub title: String,
}

#[derive(Clone)]
pub struct Cfg {
    pub files: String,
    pub srv: String,
    pub dev: String,
    pub auto: Option<String>,
    /// capacités envoyées au serveur pour le choix des formats
    pub caps: String,
}

static TX: OnceLock<Mutex<Sender<Ev>>> = OnceLock::new();
/// 0 = connexion/chargement, 1 = grille, 2 = lecture (lu par le thread Java pour la touche Retour)
pub static SCREEN: AtomicU8 = AtomicU8::new(0);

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

fn parse(s: &str) -> Vec<Item> {
    s.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            if f.next()? != "f" {
                return None;
            }
            Some(Item { id: f.next()?.into(), ts: f.next()?.parse().ok()?, views: f.next()?.parse().ok()?, ch: f.next()?.into(), title: f.next().unwrap_or("").into() })
        })
        .collect()
}

/// Fil local d'abord (affichage immédiat), puis connexion / rafraîchissement depuis le serveur.
fn boot(c: Cfg) {
    let path = format!("{}/feed.txt", c.files);
    if let Ok(s) = std::fs::read_to_string(&path) {
        let v = parse(&s);
        l!("fil en cache disque : {} vidéos ({} ms)", v.len(), ms());
        send(Ev::Feed(v, false));
    }
    let st = |p: &str| net::http(&c.srv, &format!("{p}?dev={}", c.dev)).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    loop {
        match st("/v1/login/status") {
            Some(s) if s.starts_with("s ok") => break,
            Some(s) if s.starts_with("s pending") => {
                let mut w = s.split_whitespace().skip(2);
                if let (Some(code), Some(url)) = (w.next(), w.next()) {
                    send(Ev::Login(code.into(), url.into()));
                }
            }
            Some(_) => {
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
        if let Ok(b) = net::http(&c.srv, &format!("/v1/subs?dev={}&n=200", c.dev)) {
            let s = String::from_utf8_lossy(&b);
            if s.starts_with('f') {
                let _ = std::fs::write(&path, s.as_bytes());
                let v = parse(&s);
                l!("fil du serveur : {} vidéos ({} ms)", v.len(), ms());
                send(Ev::Feed(v, true));
            }
        }
        thread::sleep(Duration::from_secs(300));
    }
}

/// Miniatures : JPEG du serveur (LAN) décodé en RVB hors du thread UI.
fn thumbs(srv: String, rx: Arc<Mutex<Receiver<String>>>) {
    loop {
        let Ok(id) = rx.lock().unwrap().recv() else { return };
        let Ok(b) = net::http(&srv, &format!("/v1/thumb?id={id}")) else { continue };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { continue };
        let Some(i) = d.info() else { continue };
        send(Ev::Thumb(id, i.width as i32, i.height as i32, px));
    }
}

const COLS: usize = 4;
const X0: f32 = 80.0;
const Y0: f32 = 140.0;
const CW: f32 = 416.0;
const TH: f32 = 234.0;
const GAP: f32 = 32.0;
const PITCH: f32 = 360.0;
const ROWS: usize = 3;

const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const TXT: Rgba = [0.85, 0.85, 0.87, 1.0];
const MUTED: Rgba = [0.55, 0.55, 0.6, 1.0];
const BG: Rgba = [0.06, 0.06, 0.07, 1.0];
const CARD: Rgba = [0.14, 0.14, 0.16, 1.0];

struct St {
    c: Cfg,
    items: Vec<Item>,
    focus: usize,
    top: usize,
    login: Option<(String, String)>,
    err: Option<String>,
    tex: HashMap<String, u32>,
    want: HashSet<String>,
    res: HashMap<String, (String, String, Instant)>,
    asked: HashSet<String>,
    focus_at: Instant,
    playing: bool,
    pending_play: Option<String>,
    drawn_once: bool,
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn age(ts: i64) -> String {
    let d = (now_unix() - ts).max(0);
    match d {
        0..3600 => format!("il y a {} min", (d / 60).max(1)),
        3600..86400 => format!("il y a {} h", d / 3600),
        _ => format!("il y a {} j", d / 86400),
    }
}

fn views(v: u64) -> String {
    match v {
        0..1000 => format!("{v} vues"),
        1000..1_000_000 => format!("{:.1} k vues", v as f64 / 1e3).replace('.', ","),
        _ => format!("{:.1} M vues", v as f64 / 1e6).replace('.', ","),
    }
}

impl St {
    fn play(&mut self, id: String) {
        if let Some((v, a, t)) = self.res.get(&id) {
            if t.elapsed() < Duration::from_secs(5 * 3600) {
                l!("lecture {id} (URL déjà résolues)");
                crate::play_urls(v.clone(), a.clone());
                self.playing = true;
                SCREEN.store(2, Relaxed);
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
        thread::spawn(move || {
            match net::resolve(&srv, &id, &dev, &caps) {
                Ok((_, v, a)) => send(Ev::Resolved(id, v, a, go)),
                Err(e) if go => send(Ev::Err(format!("Lecture impossible : {e}"))),
                Err(_) => {}
            }
        });
    }

    fn key(&mut self, k: i32) -> bool {
        if self.playing {
            if k == 4 || k == 111 {
                crate::play_stop();
                self.playing = false;
                SCREEN.store(1, Relaxed);
                return true;
            }
            return false;
        }
        let had_err = self.err.take().is_some();
        let n = self.items.len();
        if n == 0 {
            return had_err;
        }
        let f = self.focus;
        self.focus = match k {
            19 if f >= COLS => f - COLS,
            20 => (f + COLS).min(n - 1),
            21 if f % COLS > 0 => f - 1,
            22 if f % COLS < COLS - 1 && f + 1 < n => f + 1,
            23 | 66 | 96 | 85 | 126 => {
                let id = self.items[f].id.clone();
                self.play(id);
                return true;
            }
            _ => f,
        };
        let row = self.focus / COLS;
        if row < self.top {
            self.top = row;
        } else if row > self.top + 1 {
            self.top = row - 1;
        }
        self.focus_at = Instant::now();
        self.focus != f || had_err
    }

    fn sync_thumbs(&mut self, gl: &Gl, tx: &Sender<String>) {
        let n = self.items.len();
        let lo = self.top.saturating_sub(2) * COLS;
        let hi = ((self.top + ROWS + 3) * COLS).min(n);
        // d'abord les rangées visibles, puis celles autour
        let vis = (self.top * COLS)..((self.top + ROWS) * COLS).min(n);
        for i in vis.chain(lo..hi) {
            let id = &self.items[i].id;
            if !self.tex.contains_key(id) && self.want.insert(id.clone()) {
                let _ = tx.send(id.clone());
            }
        }
        let keep: HashSet<&str> = self.items[lo..hi].iter().map(|x| x.id.as_str()).collect();
        self.tex.retain(|id, t| {
            let k = keep.contains(id.as_str());
            if !k {
                gl.tex_free(*t);
            }
            k
        });
    }

    fn draw(&mut self, gl: &mut Gl) {
        if self.playing {
            gl.present([0.0; 4]);
            return;
        }
        if self.items.is_empty() {
            let cx = gl.w / 2.0;
            if let Some((code, url)) = self.login.clone() {
                let center = |gl: &mut Gl, s: &str, y: f32, px: u16, f: u8, c: Rgba| {
                    let w = gl.measure(s, px, f);
                    gl.text(s, cx - w / 2.0, y, px, f, c, gl.w);
                };
                center(gl, "Ultimate Smart Tube", 300.0, 56, 1, WHITE);
                center(gl, "Pour connecter cette TV à YouTube, ouvrez sur votre téléphone ou ordinateur :", 420.0, 30, 0, TXT);
                center(gl, &url, 500.0, 44, 1, [0.45, 0.65, 1.0, 1.0]);
                center(gl, "puis saisissez le code :", 590.0, 30, 0, TXT);
                center(gl, &code, 720.0, 96, 1, WHITE);
            } else {
                let s = self.err.clone().unwrap_or_else(|| "Chargement…".into());
                let w = gl.measure(&s, 32, 0);
                gl.text(&s, cx - w / 2.0, gl.h / 2.0, 32, 0, TXT, gl.w);
            }
            gl.present(BG);
            return;
        }
        gl.text("Abonnements", X0, 92.0, 40, 1, WHITE, 800.0);
        if let Some(e) = &self.err {
            let e = e.clone();
            let w = gl.measure(&e, 22, 0);
            gl.text(&e, gl.w - X0 - w, 92.0, 22, 0, [1.0, 0.45, 0.4, 1.0], 900.0);
        }
        let n = self.items.len();
        for i in (self.top * COLS)..((self.top + ROWS) * COLS).min(n) {
            let it = &self.items[i];
            let (row, col) = ((i / COLS - self.top) as f32, (i % COLS) as f32);
            let (x, y) = (X0 + col * (CW + GAP), Y0 + row * PITCH);
            let foc = i == self.focus;
            if foc {
                gl.rect(x - 6.0, y - 6.0, CW + 12.0, TH + 12.0, WHITE);
            }
            match self.tex.get(&it.id) {
                Some(&t) => gl.image(t, x, y, CW, TH, 1.0),
                None => gl.rect(x, y, CW, TH, CARD),
            }
            let (title, meta) = (it.title.clone(), format!("{} · {} · {}", it.ch, views(it.views), age(it.ts)));
            gl.text_wrap(&title, x, y + TH + 36.0, 32.0, 26, if foc { 1 } else { 0 }, if foc { WHITE } else { TXT }, CW, 2);
            gl.text(&meta, x, y + TH + 102.0, 21, 0, MUTED, CW);
        }
        gl.present(BG);
    }
}

fn run(c: Cfg, rx: Receiver<Ev>) {
    let (ttx, trx) = channel::<String>();
    let trx = Arc::new(Mutex::new(trx));
    for i in 0..3 {
        let (s, r) = (c.srv.clone(), trx.clone());
        thread::Builder::new().name(format!("thumb{i}")).spawn(move || thumbs(s, r)).unwrap();
    }
    let mut st = St {
        c: c.clone(),
        items: vec![],
        focus: 0,
        top: 0,
        login: None,
        err: None,
        tex: HashMap::new(),
        want: HashSet::new(),
        res: HashMap::new(),
        asked: HashSet::new(),
        focus_at: Instant::now(),
        playing: false,
        pending_play: None,
        drawn_once: false,
    };
    let mut auto = c.auto.clone();
    let mut gl: Option<Gl> = None;
    let mut win = 0usize;
    let mut dirty = true;
    loop {
        // délai : réveil pour le préchargement au focus (300 ms après le dernier déplacement)
        let wait = Duration::from_millis(300).saturating_sub(st.focus_at.elapsed()).max(Duration::from_millis(20));
        let first = match rx.recv_timeout(if st.items.is_empty() || st.playing { Duration::from_secs(1) } else { wait }) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        for ev in first.into_iter().chain(std::iter::from_fn(|| rx.try_recv().ok())) {
            match ev {
                Ev::Surf(w, ww, hh) => {
                    l!("surface interface reçue ({} ms)", ms());
                    if let Some(g) = gl.as_mut() {
                        unsafe { crate::ffi::ANativeWindow_release(w as _) };
                        g.resize(ww, hh);
                    } else {
                        gl = Gl::new(w, ww, hh);
                        win = w;
                        l!("interface {ww}x{hh} prête ({} ms)", ms());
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
                Ev::Feed(v, from_net) => {
                    let fid = st.items.get(st.focus).map(|x| x.id.clone());
                    st.items = v;
                    st.focus = fid.and_then(|f| st.items.iter().position(|x| x.id == f)).unwrap_or(0);
                    st.top = (st.focus / COLS).saturating_sub(1);
                    if from_net {
                        st.login = None;
                        st.err = None;
                    }
                    if !st.playing {
                        SCREEN.store(1, Relaxed);
                    }
                    dirty = true;
                }
                Ev::Login(code, url) => {
                    st.login = Some((code, url));
                    st.err = None;
                    dirty = true;
                }
                Ev::Thumb(id, w, h, px) => {
                    st.want.remove(&id);
                    if let Some(g) = gl.as_ref() {
                        if st.items.iter().any(|x| x.id == id) && !st.tex.contains_key(&id) {
                            st.tex.insert(id, g.tex_rgb(w, h, &px));
                            dirty = true;
                        }
                    }
                }
                Ev::Resolved(id, v, a, go) => {
                    st.res.insert(id.clone(), (v.clone(), a.clone(), Instant::now()));
                    if go && st.pending_play.as_deref() == Some(id.as_str()) {
                        st.pending_play = None;
                        l!("lecture {id} (résolue à la demande)");
                        crate::play_urls(v, a);
                        st.playing = true;
                        SCREEN.store(2, Relaxed);
                        dirty = true;
                    }
                }
                Ev::Stopped => {
                    if st.playing {
                        st.playing = false;
                        SCREEN.store(1, Relaxed);
                        dirty = true;
                    }
                }
                Ev::Err(e) => {
                    st.err = Some(e);
                    dirty = true;
                }
            }
        }
        if let Some(id) = auto.take_if(|_| crate::vwin_ready()) {
            st.play(id);
            dirty = true;
        }
        // préchargement : focus immobile depuis 300 ms -> URL résolues avant le clic
        if !st.playing && !st.items.is_empty() && st.focus_at.elapsed() >= Duration::from_millis(300) {
            let id = st.items[st.focus.min(st.items.len() - 1)].id.clone();
            if !st.res.contains_key(&id) {
                st.resolve(id, false);
            }
        }
        if let Some(g) = gl.as_mut() {
            if !st.playing {
                st.sync_thumbs(g, &ttx);
            }
            if dirty {
                st.draw(g);
                dirty = false;
                if !st.drawn_once && !st.items.is_empty() {
                    st.drawn_once = true;
                    l!("PREMIÈRE GRILLE AFFICHÉE {} ms", ms());
                }
            }
        }
    }
}
