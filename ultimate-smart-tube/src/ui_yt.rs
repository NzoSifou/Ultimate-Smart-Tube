//! Fonctions « YouTube complet » de l'interface : barre du lecteur (chaîne, description, abonnement,
//! j'aime / je n'aime pas, commentaires), panneaux latéraux, page de chaîne.
//! Module enfant de `ui` : accède directement à l'état `St`.
use super::{BLACK, Ev, GHOST, Item, RED, Row, St, WHITE, send};
use crate::gl::{Gl, Rgba};
use crate::net;
use std::thread;
use std::time::{Duration, Instant};

/// Index des boutons du lecteur (0 = barre de progression).
pub const B_CHAN: usize = 1;
pub const B_DESC: usize = 2;
pub const B_SUB: usize = 3;
pub const B_PREV: usize = 4;
pub const PLAY: usize = 5;
pub const B_NEXT: usize = 6;
pub const B_LIKE: usize = 7;
pub const B_DISLIKE: usize = 8;
pub const B_COMM: usize = 9;

#[derive(Clone, Default)]
pub struct VInfo {
    pub id: String,
    pub ch: String,
    pub ch_name: String,
    pub subs: u64,
    pub subbed: bool,
    pub views: u64,
    pub likes: u64,
    pub rating: String,
    pub ts: i64,
    pub desc: Vec<String>,
}

#[derive(Clone)]
pub struct Cmt {
    pub author: String,
    pub likes: u64,
    pub ts: i64,
    pub replies: u64,
    pub text: String,
}

#[derive(Clone, Default)]
pub struct Chan {
    pub id: String,
    pub name: String,
    pub subs: u64,
    pub subbed: bool,
    pub count: u64,
    pub handle: String,
    pub items: Vec<Item>,
}

/// 16900000 -> « 16,9 M »
pub fn count(n: u64) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..1_000_000 => format!("{:.1} k", n as f64 / 1e3).replace(".0 ", " ").replace('.', ","),
        1_000_000..1_000_000_000 => format!("{:.1} M", n as f64 / 1e6).replace(".0 ", " ").replace('.', ","),
        _ => format!("{:.1} Md", n as f64 / 1e9).replace('.', ","),
    }
}

fn q(c: &super::Cfg, path: &str) -> Result<String, String> {
    net::http(&c.srv, &format!("{path}&dev={}", c.dev)).map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn fetch_info(c: &super::Cfg, id: &str) {
    let (c, id) = (c.clone(), id.to_owned());
    thread::spawn(move || {
        let Ok(s) = q(&c, &format!("/v1/video?id={id}")) else { return };
        let mut v = VInfo { id: id.clone(), ..Default::default() };
        for l in s.lines() {
            let (k, x) = l.split_at(l.len().min(2));
            match k.trim() {
                "c" => v.ch = x.into(),
                "n" => v.ch_name = x.into(),
                "s" => v.subs = x.parse().unwrap_or(0),
                "S" => v.subbed = x == "1",
                "v" => v.views = x.parse().unwrap_or(0),
                "l" => v.likes = x.parse().unwrap_or(0),
                "r" => v.rating = x.into(),
                "p" => v.ts = x.parse().unwrap_or(0),
                "D" => v.desc.push(x.into()),
                _ => {}
            }
        }
        send(Ev::Info(v));
    });
}

pub fn fetch_avatar(c: &super::Cfg, ch: &str) {
    let (c, ch) = (c.clone(), ch.to_owned());
    thread::spawn(move || {
        let Ok(b) = net::http(&c.srv, &format!("/v1/avatar?ch={ch}&dev={}", c.dev)) else { return };
        let mut d = zune_jpeg::JpegDecoder::new(&b);
        let Ok(px) = d.decode() else { return };
        let Some(i) = d.info() else { return };
        send(Ev::Avatar(ch, i.width as i32, i.height as i32, px));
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
                        v.push(Cmt { author: f[1].into(), likes: f[2].parse().unwrap_or(0), ts: f[3].parse().unwrap_or(0), replies: f[4].parse().unwrap_or(0), text: f[5].replace(" ⏎ ", " ") });
                    }
                }
                send(Ev::Comments(id, v, next, page.is_some()));
            }
            Err(e) => send(Ev::Err(e)),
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
                if f.len() >= 8 && f[0] == "f" {
                    let ts: i64 = f[2].parse().unwrap_or(0);
                    let views = super::views(f[3].parse().unwrap_or(0));
                    k.items.push(Item { id: f[1].into(), ts, ch: f[4].into(), title: f[5].into(), short: f[6] == "1", dur: f[7].into(), meta: format!("{views} • {}", super::age(ts)), live: false });
                    continue;
                }
                let (key, x) = l.split_at(l.len().min(2));
                match key.trim() {
                    "n" => k.name = x.into(),
                    "s" => k.subs = x.parse().unwrap_or(0),
                    "S" => k.subbed = x == "1",
                    "k" => k.count = x.parse().unwrap_or(0),
                    "h" => k.handle = x.into(),
                    _ => {}
                }
            }
            send(Ev::Chan(k));
        }
        Err(e) => send(Ev::Err(format!("Chaîne : {e}"))),
    });
}

/// Rangées d'une page de chaîne : vidéos puis Shorts.
pub fn chan_rows(k: &Chan) -> Vec<Row> {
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
        }
        self.tab = 2;
        self.rail = false;
        self.hdr = true;
        self.chan = Some(Chan { id: ch.into(), ..Default::default() });
        self.chan_rows.clear();
        self.reset_focus();
        self.want_avatar(ch);
        fetch_channel(&self.c, ch);
    }

    pub(super) fn close_channel(&mut self) {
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
        if let Some((ch, _)) = self.confirm.take() {
            if matches!(k, 23 | 66 | 96) {
                self.do_toggle_sub(&ch);
            }
        }
        true
    }

    pub(super) fn draw_confirm(&self, gl: &mut Gl) {
        let Some((_, name)) = &self.confirm else { return };
        gl.rect(0.0, 0.0, gl.w, gl.h, [0.0, 0.0, 0.0, 0.6]);
        let (w, h) = (760.0, 300.0);
        let (x, y) = ((gl.w - w) / 2.0, (gl.h - h) / 2.0);
        gl.rrect(x, y, w, h, 28.0, [0.13, 0.13, 0.13, 1.0]);
        gl.text_wrap(&format!("Se désabonner de {name} ?"), x + 48.0, y + 84.0, 44.0, 34, 1, WHITE, w - 96.0, 2);
        let bw = gl.measure("Se désabonner", 26, 1) + 56.0;
        gl.rrect(x + w - bw - 48.0, y + h - 104.0, bw, 60.0, 30.0, WHITE);
        gl.text("Se désabonner", x + w - bw - 20.0, y + h - 64.0, 26, 1, BLACK, bw);
        gl.text("OK : confirmer  •  Retour : annuler", x + 48.0, y + h - 64.0, 22, 0, [0.7, 0.7, 0.7, 1.0], w - bw - 120.0);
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

    fn open_panel(&mut self, p: u8) {
        self.panel = p;
        self.pscroll = 0;
        self.desc_wrap.clear();
        if p == 2 {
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

    /// Touches dans un panneau (description, commentaires).
    fn key_panel(&mut self, k: i32) -> bool {
        match k {
            4 | 111 | 21 => {
                self.panel = 0;
                self.show_ov();
            }
            19 => self.pscroll = self.pscroll.saturating_sub(1),
            20 => {
                let max = if self.panel == 1 { self.desc_wrap.len().saturating_sub(8) } else { self.comments.len().saturating_sub(1) };
                self.pscroll = (self.pscroll + 1).min(max);
                // commentaires : on charge la suite en approchant de la fin
                if self.panel == 2 && !self.cload && self.pscroll + 4 >= self.comments.len() {
                    if let (Some(n), Some(id)) = (self.cnext.clone(), self.comments_for.clone()) {
                        self.cload = true;
                        fetch_comments(&self.c, &id, Some(n));
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// Touches du lecteur : barre de progression + boutons (chaîne, description, abonnement,
    /// précédente / lecture / suivante, j'aime, je n'aime pas, commentaires).
    pub(super) fn key_play(&mut self, k: i32) -> bool {
        if self.panel != 0 {
            return self.key_panel(k);
        }
        let vis = self.ov_visible();
        match k {
            4 | 111 => {
                if vis {
                    self.ov_until = Instant::now();
                    self.ov_hide = true;
                    self.seek = None;
                } else {
                    self.stop_playing();
                }
                return true;
            }
            85 | 126 | 127 => self.paused = crate::play_pause(),
            89 => self.seek_by(-10_000),
            90 => self.seek_by(10_000),
            _ if !vis => self.ov_focus = PLAY,
            19 => self.ov_focus = 0,
            20 if self.ov_focus == 0 => self.ov_focus = PLAY,
            21 if self.ov_focus == 0 => self.seek_by(-10_000),
            22 if self.ov_focus == 0 => self.seek_by(10_000),
            21 => self.ov_focus = (self.ov_focus - 1).max(1),
            22 => self.ov_focus = (self.ov_focus + 1).min(B_COMM),
            23 | 66 | 96 => match self.ov_focus {
                B_CHAN => {
                    let ch = self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default();
                    self.stop_playing();
                    self.open_channel(&ch);
                    return true;
                }
                B_DESC => self.open_panel(1),
                B_SUB => {
                    let ch = self.info.as_ref().map(|i| i.ch.clone()).unwrap_or_default();
                    self.toggle_sub(&ch);
                }
                B_PREV => self.adjacent(-1),
                B_NEXT => self.adjacent(1),
                B_LIKE => self.toggle_rate("like"),
                B_DISLIKE => self.toggle_rate("dislike"),
                B_COMM => self.open_panel(2),
                _ => self.paused = crate::play_pause(),
            },
            _ => {}
        }
        self.show_ov();
        true
    }

    // ---------- dessin ----------

    fn round_btn(gl: &mut Gl, x: f32, y: f32, foc: bool) -> Rgba {
        gl.circle(x, y, 36.0, if foc { WHITE } else { GHOST });
        if foc { BLACK } else { WHITE }
    }

    /// Pouce (j'aime ; retourné pour je n'aime pas), plein si actif.
    fn thumb(gl: &mut Gl, x: f32, y: f32, down: bool, full: bool, c: Rgba) {
        let s = if down { -1.0 } else { 1.0 };
        let yy = |d: f32| y + d * s;
        let (a, b) = (yy(-2.0).min(yy(14.0)), (yy(-2.0) - yy(14.0)).abs());
        if full {
            gl.rrect(x - 8.0, a, 20.0, b, 3.0, c);
        } else {
            gl.ring(x - 8.0, a, 20.0, b, 3.0, 2.5, c);
        }
        gl.rect(x - 15.0, a + 1.0, 5.0, b - 1.0, c);
        let (ta, tb) = (yy(-16.0).min(yy(-1.0)), (yy(-16.0) - yy(-1.0)).abs());
        gl.rrect(x - 6.0, ta, 8.0, tb, 4.0, c);
    }

    fn pill(gl: &mut Gl, x: f32, y: f32, s: &str, foc: bool) -> f32 {
        let w = gl.measure(s, 28, 1) + 56.0;
        gl.rrect(x, y - 36.0, w, 72.0, 36.0, if foc { WHITE } else { GHOST });
        gl.text(s, x + 28.0, y + 10.0, 28, 1, if foc { BLACK } else { WHITE }, w);
        w
    }

    /// Rangée de boutons du lecteur, disposée comme l'appli YouTube TV.
    pub(super) fn draw_buttons(&self, gl: &mut Gl) {
        let (cy, f) = (790.0, self.ov_focus);
        let info = self.info.as_ref();
        // chaîne (avatar)
        let x = 132.0;
        if f == B_CHAN {
            gl.circle(x, cy, 41.0, WHITE);
        }
        match info.and_then(|i| self.avatars.get(&i.ch)) {
            Some(&t) => gl.rimage(t, x - 36.0, cy - 36.0, 72.0, 72.0, 36.0, 1.0),
            None => {
                gl.circle(x, cy, 36.0, GHOST);
            }
        }
        // description, abonnement
        let w = Self::pill(gl, 186.0, cy, "Description", f == B_DESC);
        let subbed = info.is_some_and(|i| i.subbed);
        Self::pill(gl, 186.0 + w + 14.0, cy, if subbed { "Abonné" } else { "S'abonner" }, f == B_SUB);
        // précédente, lecture/pause, suivante
        let cx = 960.0;
        for (i, dx) in [(B_PREV, -102.0f32), (B_NEXT, 102.0)] {
            let x = cx + dx;
            let ic = Self::round_btn(gl, x, cy, f == i);
            let s = if i == B_PREV { -1.0 } else { 1.0 };
            gl.tri((x - 9.0 * s, cy - 12.0), (x - 9.0 * s, cy + 12.0), (x + 7.0 * s, cy), ic);
            gl.rect(if i == B_PREV { x - 13.0 } else { x + 9.0 }, cy - 12.0, 4.0, 24.0, ic);
        }
        let foc = f == PLAY;
        gl.circle(cx, cy, 48.0, if foc { WHITE } else { GHOST });
        let ic = if foc { BLACK } else { WHITE };
        if self.paused {
            gl.tri((cx - 11.0, cy - 17.0), (cx - 11.0, cy + 17.0), (cx + 17.0, cy), ic);
        } else {
            gl.rect(cx - 14.0, cy - 16.0, 9.0, 32.0, ic);
            gl.rect(cx + 5.0, cy - 16.0, 9.0, 32.0, ic);
        }
        // j'aime, je n'aime pas, commentaires
        let r = info.map_or("", |i| i.rating.as_str());
        let ic = Self::round_btn(gl, 1594.0, cy, f == B_LIKE);
        Self::thumb(gl, 1594.0, cy, false, r == "like", ic);
        let ic = Self::round_btn(gl, 1676.0, cy, f == B_DISLIKE);
        Self::thumb(gl, 1676.0, cy, true, r == "dislike", ic);
        let ic = Self::round_btn(gl, 1758.0, cy, f == B_COMM);
        gl.ring(1758.0 - 16.0, cy - 14.0, 32.0, 24.0, 6.0, 3.0, ic);
        gl.tri((1758.0 - 8.0, cy + 9.0), (1758.0 - 8.0, cy + 18.0), (1758.0 + 2.0, cy + 9.0), ic);
        // libellé du bouton sélectionné (comme les infobulles de l'appli TV)
        let label = match f {
            B_CHAN => info.map(|i| i.ch_name.clone()),
            B_LIKE => Some(info.map_or("J'aime".into(), |i| format!("J'aime • {}", count(i.likes)))),
            B_DISLIKE => Some("Je n'aime pas".into()),
            B_COMM => Some("Commentaires".into()),
            B_PREV => Some("Vidéo précédente".into()),
            B_NEXT => Some("Vidéo suivante".into()),
            _ => None,
        };
        if let Some(l) = label {
            let x = match f {
                B_CHAN => 132.0,
                B_LIKE => 1594.0,
                B_DISLIKE => 1676.0,
                B_COMM => 1758.0,
                B_PREV => 858.0,
                _ => 1062.0,
            };
            let w = gl.measure(&l, 24, 0);
            let lx = (x - w / 2.0).clamp(40.0, gl.w - w - 40.0);
            gl.text(&l, lx, 875.0, 24, 0, WHITE, 900.0);
        }
    }

    /// Panneau latéral (description / commentaires), feuille sombre à droite comme l'appli TV.
    pub(super) fn draw_panel(&mut self, gl: &mut Gl) {
        let (x0, y0, w, h) = (1176.0, 36.0, 708.0, 1008.0);
        gl.rrect(x0, y0, w, h, 32.0, [0.13, 0.13, 0.13, 0.97]);
        let (tx, tw) = (x0 + 36.0, w - 72.0);
        if self.panel == 1 {
            let Some(i) = self.info.clone() else {
                gl.text("Chargement…", tx, y0 + 80.0, 28, 0, WHITE, tw);
                return;
            };
            let title = self.playing.as_ref().map(|p| p.title.clone()).unwrap_or_default();
            let n = gl.text_wrap(&title, tx, y0 + 74.0, 44.0, 34, 1, WHITE, tw, 3).max(1);
            let mut y = y0 + 74.0 + n as f32 * 44.0 + 30.0;
            if let Some(&t) = self.avatars.get(&i.ch) {
                gl.rimage(t, tx, y - 6.0, 56.0, 56.0, 28.0, 1.0);
            }
            gl.text(&i.ch_name, tx + 72.0, y + 18.0, 28, 1, WHITE, tw - 72.0);
            gl.text(&format!("{} d'abonnés", count(i.subs)), tx + 72.0, y + 50.0, 22, 0, [0.7, 0.7, 0.7, 1.0], tw - 72.0);
            y += 104.0;
            let stats = format!("{} vues • {} • {} j'aime", count(i.views), super::age(i.ts), count(i.likes));
            gl.text(&stats, tx, y, 26, 1, WHITE, tw);
            y += 24.0;
            gl.rect(tx, y, tw, 2.0, [0.3, 0.3, 0.3, 1.0]);
            y += 44.0;
            if self.desc_wrap.is_empty() {
                for l in &i.desc {
                    if l.trim().is_empty() {
                        self.desc_wrap.push(String::new());
                        continue;
                    }
                    // découpe à la largeur du panneau
                    let mut line = String::new();
                    for word in l.split(' ') {
                        let t = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
                        if gl.measure(&t, 24, 0) > tw && !line.is_empty() {
                            self.desc_wrap.push(std::mem::take(&mut line));
                            line = word.to_owned();
                        } else {
                            line = t;
                        }
                    }
                    self.desc_wrap.push(line);
                }
            }
            for l in self.desc_wrap.iter().skip(self.pscroll) {
                if y > y0 + h - 30.0 {
                    break;
                }
                gl.text(l, tx, y, 24, 0, [0.88, 0.88, 0.88, 1.0], tw);
                y += 34.0;
            }
        } else {
            gl.text("Commentaires", tx, y0 + 74.0, 36, 1, WHITE, tw);
            let mut y = y0 + 140.0;
            if self.comments.is_empty() {
                gl.text(if self.cload { "Chargement…" } else { "Aucun commentaire" }, tx, y + 20.0, 26, 0, [0.7, 0.7, 0.7, 1.0], tw);
            }
            for (k, c) in self.comments.iter().enumerate().skip(self.pscroll) {
                if y > y0 + h - 120.0 {
                    break;
                }
                if k == self.pscroll {
                    gl.rrect(tx - 16.0, y - 10.0, tw + 32.0, 6.0, 3.0, [1.0, 1.0, 1.0, 0.0]);
                }
                gl.text(&format!("{} • {}", c.author, super::age(c.ts)), tx, y + 24.0, 24, 1, [0.85, 0.85, 0.85, 1.0], tw);
                let n = gl.text_wrap(&c.text, tx, y + 60.0, 34.0, 26, 0, WHITE, tw, 5).max(1);
                y += 60.0 + n as f32 * 34.0;
                let mut meta = format!("👍 {}", count(c.likes));
                if c.replies > 0 {
                    meta.push_str(&format!("   •   {} réponse{}", c.replies, if c.replies > 1 { "s" } else { "" }));
                }
                gl.text(&meta, tx, y + 4.0, 22, 0, [0.65, 0.65, 0.65, 1.0], tw);
                y += 48.0;
            }
            if self.pscroll > 0 {
                gl.text("▲", x0 + w - 60.0, y0 + 74.0, 26, 0, [0.6, 0.6, 0.6, 1.0], 40.0);
            }
        }
    }

    /// En-tête de la page de chaîne (avatar, nom, abonnés, bouton S'abonner) ; glisse vers le haut en descendant.
    pub(super) fn draw_chan_header(&self, gl: &mut Gl, sx: f32, dy: f32) {
        let Some(k) = &self.chan else { return };
        let (x, y) = (156.0 + sx, 70.0 + dy);
        match self.avatars.get(&k.id) {
            Some(&t) => gl.rimage(t, x, y, 132.0, 132.0, 66.0, 1.0),
            None => gl.circle(x + 66.0, y + 66.0, 66.0, [0.2, 0.2, 0.2, 1.0]),
        }
        let name = if k.name.is_empty() { "Chargement…" } else { &k.name };
        gl.text(name, x + 164.0, y + 52.0, 44, 1, WHITE, 1300.0);
        if !k.name.is_empty() {
            let line = format!("{} • {} d'abonnés • {} vidéos", k.handle, count(k.subs), count(k.count));
            gl.text(&line, x + 164.0, y + 92.0, 24, 0, [0.7, 0.7, 0.7, 1.0], 1300.0);
            let foc = self.hdr && !self.rail;
            let label = if k.subbed { "Abonné" } else { "S'abonner" };
            let w = gl.measure(label, 26, 1) + 56.0;
            let bg = if foc { WHITE } else if k.subbed { GHOST } else { [0.95, 0.95, 0.95, 0.9] };
            gl.rrect(x + 164.0, y + 112.0, w, 56.0, 28.0, bg);
            gl.text(label, x + 192.0, y + 149.0, 26, 1, if foc || !k.subbed { BLACK } else { WHITE }, w);
            if foc {
                gl.ring(x + 158.0, y + 106.0, w + 12.0, 68.0, 34.0, 4.0, [1.0, 1.0, 1.0, 0.6]);
            }
        }
        let _ = RED;
    }

    pub(super) fn after_comments(&mut self) {
        self.cload = false;
        let _ = Duration::ZERO;
    }
}
