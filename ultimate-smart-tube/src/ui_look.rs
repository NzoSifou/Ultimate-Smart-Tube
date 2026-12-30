//! Paramètres › Affichage : couleurs de la barre de lecture, cadre des cartes (couleur unie, dégradé, ou chaque
//! côté uni ou en dégradé), boutons du lecteur affichés ; sélecteur de couleur commun (aussi pour SponsorBlock) : couleurs
//! prêtes, teinte / saturation / luminosité, rouge / vert / bleu et code hexadécimal.

use super::yt::BTN_KEYS;
use super::{BLACK, FOC, St, TXT, WHITE};
use crate::gl::{Gl, Rgba};
use crate::ic;
use crate::paint::{self, Paint};

const OPT: Rgba = [0.2, 0.2, 0.2, 1.0];
const OPT_F: Rgba = [0.3, 0.3, 0.3, 1.0];
const POP: Rgba = [0.13, 0.13, 0.13, 1.0];
const TRACK: Rgba = [1.0, 1.0, 1.0, 0.3];

/// Couleur que le sélecteur modifie.
#[derive(Clone)]
pub enum Target {
    /// couleur n° i d'une peinture des réglages (clé)
    Paint(&'static str, usize),
    /// catégorie SponsorBlock
    Sb(&'static str),
}

pub struct Pick {
    pub t: Target,
    pub row: usize,
    pub col: usize,
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub c: Rgba,
    pub orig: Rgba,
    /// code hexadécimal en cours de saisie : chiffre sélectionné
    pub edit: Option<usize>,
    /// la couleur peut être retirée (dégradé de plus de 2 couleurs)
    pub del: bool,
}

impl Pick {
    pub fn new(t: Target, c: Rgba, del: bool) -> Pick {
        let (h, s, v) = paint::to_hsv(c);
        let col = paint::PRESETS.iter().position(|p| paint::hex(*p) == paint::hex(c)).unwrap_or(0);
        Pick { t, row: if col >= 9 { 1 } else { 0 }, col: col % 9, h, s, v, c, orig: c, edit: None, del }
    }
    fn set_rgb(&mut self, c: Rgba) {
        let (h, s, v) = paint::to_hsv(c);
        if s > 0.001 && v > 0.001 {
            self.h = h;
        }
        if v > 0.001 {
            self.s = s;
        }
        self.v = v;
        self.c = c;
    }
}

#[derive(Default)]
pub struct Look {
    pub row: usize,
    pub col: usize,
    /// éditeur d'une couleur de la barre (couleur inactive, active, unique), ouvert depuis la page de la barre
    pub sub: Option<&'static str>,
    pub srow: usize,
    pub scol: usize,
    /// limite sélectionnée dans la répartition d'un dégradé
    pub handle: usize,
    pub pick: Option<Pick>,
    /// galerie des dégradés prêts ouverte : peinture à changer, dégradé visé
    pub gal: Option<(&'static str, usize)>,
    /// peinture quittée pour chaque type (unie, dégradé, par côté) : retrouvée en revenant dessus
    pub keep: [Option<Paint>; 3],
    /// réglages modifiés sur place, envoyés (synchronisation) en quittant la page
    pub dirty: Vec<&'static str>,
}

/// Côtés du cadre des cartes, modifiés comme des peintures à part entière (morceaux du réglage « frame »).
const SIDES: [&str; 4] = ["frame#0", "frame#1", "frame#2", "frame#3"];
const SIDE_N: [&str; 4] = ["Haut", "Droite", "Bas", "Gauche"];

fn side_of(k: &str) -> Option<usize> {
    SIDES.iter().position(|s| *s == k)
}

/// Galerie des dégradés prêts : par rangée.
const GAL: usize = 6;

/// Valeur par défaut des couleurs (YouTube : barre blanche, rouge quand elle est sélectionnée ; cadre blanc).
fn paint_def(k: &str) -> &'static str {
    match k {
        "bar_in" => "ffffff",
        "bar_act" | "bar_one" => "ff0033",
        _ => "f1f1f1",
    }
}

/// Anciennes couleurs prédéfinies (réglages « accent » et « barcolor » d'avant).
fn legacy_rgba(v: &str) -> Option<Rgba> {
    Some(match v {
        "red" => [1.0, 0.0, 0.2, 1.0],
        "green" => [0.15, 0.85, 0.35, 1.0],
        "blue" => [0.24, 0.6, 1.0, 1.0],
        "purple" => [0.62, 0.35, 1.0, 1.0],
        "pink" => [1.0, 0.35, 0.7, 1.0],
        "orange" => [1.0, 0.55, 0.1, 1.0],
        "yellow" => [1.0, 0.85, 0.1, 1.0],
        "cyan" => [0.1, 0.85, 0.9, 1.0],
        "white" => WHITE,
        _ => return None,
    })
}

/// Rangées de la page de la barre de lecture.
#[derive(Clone, Copy, PartialEq)]
enum BarRow {
    Mode,
    Paint(&'static str),
    Span,
    Reset,
}

/// Rangées de l'éditeur d'une peinture.
#[derive(Clone, Copy, PartialEq)]
enum PRow {
    Kind,
    Solid,
    Cols,
    Split,
    Angle,
    Presets,
    Side(usize),
}

impl St {
    /// Peinture d'un réglage (anciens réglages repris tant qu'aucune couleur n'a été choisie).
    pub(super) fn paint(&self, k: &str) -> Paint {
        if let Some(i) = side_of(k) {
            return match self.paint("frame") {
                Paint::Sides(s) => s[i].clone(),
                p => Paint::Solid(p.first()),
            };
        }
        if let Some(p) = Paint::parse(self.pref(k)) {
            return p;
        }
        let old = match k {
            "frame" => legacy_rgba(self.pref("accent")),
            "bar_one" => legacy_rgba(self.pref("barcolor")),
            _ => None,
        };
        old.map(Paint::Solid).or_else(|| Paint::parse(paint_def(k))).unwrap_or(Paint::Solid(WHITE))
    }

    /// Fonctionnement de la barre : « yt » (couleur inactive, couleur active quand la barre est sélectionnée) ou
    /// « one » (une seule couleur).
    pub(super) fn bar_mode(&self) -> &str {
        match self.pref("bar_mode") {
            "" => {
                if matches!(self.pref("barcolor"), "yt" | "") {
                    "yt"
                } else {
                    "one"
                }
            }
            m => m,
        }
    }

    /// Peinture de la partie lue de la barre (`foc` : barre sélectionnée).
    pub(super) fn bar_paint(&self, foc: bool) -> Paint {
        if self.bar_mode() == "one" {
            self.paint("bar_one")
        } else if foc {
            self.paint("bar_act")
        } else {
            self.paint("bar_in")
        }
    }

    /// Dégradé étalé sur toute la barre (la lecture le dévoile) plutôt que sur la seule partie lue.
    pub(super) fn bar_full(&self) -> bool {
        self.pref("bar_span") != "played"
    }

    fn put(&mut self, k: &'static str, v: String) {
        self.prefs.insert(k.to_owned(), v);
        if !self.look.dirty.contains(&k) {
            self.look.dirty.push(k);
        }
    }

    fn put_paint(&mut self, k: &'static str, p: &Paint) {
        if let Some(i) = side_of(k) {
            let old = self.paint("frame");
            let np = Paint::sides(|j| match &old {
                _ if j == i => p.clone(),
                Paint::Sides(s) => s[j].clone(),
                o => Paint::Solid(o.first()),
            });
            return self.put("frame", np.to_str());
        }
        self.put(k, p.to_str());
    }

    /// Réglages modifiés : enregistrés et synchronisés.
    fn look_commit(&mut self) {
        for k in std::mem::take(&mut self.look.dirty) {
            let v = self.pref(k).to_owned();
            self.set_pref(k, &v);
        }
    }

    // ---------- touches ----------

    /// Touches d'une page « Affichage » (1 barre de lecture, 2 cadre des cartes, 3 boutons du lecteur).
    pub(super) fn key_look(&mut self, id: u8, k: i32) -> bool {
        if self.look.pick.is_some() {
            return self.key_pick(k);
        }
        if self.look.gal.is_some() {
            return self.key_gal(k);
        }
        let back = matches!(k, 4 | 111);
        // éditeur d'une couleur de la barre ou d'un côté du cadre
        if let Some(pk) = self.look.sub {
            if back {
                self.look.sub = None;
                return true;
            }
            let (mut r, mut c) = (self.look.srow, self.look.scol);
            self.key_ped(k, pk, false, &mut r, &mut c);
            (self.look.srow, self.look.scol) = (r, c);
            return true;
        }
        match id {
            1 => {
                if back {
                    self.look_commit();
                    self.set_in = false;
                    return true;
                }
                self.key_bar(k);
            }
            2 => {
                if back {
                    self.look_commit();
                    self.set_in = false;
                    return true;
                }
                let (mut r, mut c) = (self.look.row, self.look.col);
                self.key_ped(k, "frame", true, &mut r, &mut c);
                (self.look.row, self.look.col) = (r, c);
            }
            _ => {
                if back {
                    self.look_commit();
                    self.set_in = false;
                    return true;
                }
                let n = BTN_KEYS.len();
                match k {
                    19 => self.look.row = self.look.row.saturating_sub(1),
                    20 => self.look.row = (self.look.row + 1).min(n - 1),
                    23 | 66 | 96 => {
                        let key = BTN_KEYS[self.look.row.min(n - 1)].1;
                        let mut off: Vec<String> = self.pref("pbtn_off").split(',').filter(|x| !x.is_empty()).map(str::to_owned).collect();
                        if let Some(p) = off.iter().position(|x| x == key) {
                            off.remove(p);
                        } else {
                            off.push(key.to_owned());
                        }
                        self.put("pbtn_off", off.join(","));
                    }
                    _ => {}
                }
            }
        }
        true
    }

    fn bar_rows(&self) -> Vec<BarRow> {
        let mut v = vec![BarRow::Mode];
        if self.bar_mode() == "one" {
            v.push(BarRow::Paint("bar_one"));
        } else {
            v.push(BarRow::Paint("bar_in"));
            v.push(BarRow::Paint("bar_act"));
        }
        v.push(BarRow::Span);
        v.push(BarRow::Reset);
        v
    }

    fn key_bar(&mut self, k: i32) {
        let rows = self.bar_rows();
        let r = self.look.row.min(rows.len() - 1);
        let ok = matches!(k, 23 | 66 | 96);
        match (k, rows[r]) {
            (19, _) => self.look.row = r.saturating_sub(1),
            (20, _) => self.look.row = (r + 1).min(rows.len() - 1),
            (21 | 22, BarRow::Mode) => self.put("bar_mode", if k == 21 { "yt" } else { "one" }.into()),
            (21 | 22, BarRow::Span) => self.put("bar_span", if k == 21 { "full" } else { "played" }.into()),
            (_, BarRow::Paint(pk)) if ok || k == 22 => {
                self.look_sub(pk);
            }
            (_, BarRow::Reset) if ok => {
                self.put("bar_mode", "yt".into());
                self.put("bar_in", "ffffff".into());
                self.put("bar_act", "ff0033".into());
                self.put("bar_one", "ff0033".into());
                self.put("bar_span", "full".into());
                self.look.row = 0;
            }
            _ => {}
        }
    }

    /// Ouvre l'éditeur d'une couleur de la barre ou d'un côté du cadre, sur son type actuel.
    fn look_sub(&mut self, pk: &'static str) {
        self.look.scol = matches!(self.paint(pk), Paint::Lin { .. }) as usize;
        self.look.sub = Some(pk);
        self.look.srow = 0;
        self.look.handle = 0;
        self.look.keep = Default::default();
    }

    /// `side` : côté du cadre (dégradé le long du côté, sans angle à régler).
    fn ped_rows(p: &Paint, side: bool) -> Vec<PRow> {
        match p {
            Paint::Lin { .. } if side => vec![PRow::Kind, PRow::Cols, PRow::Split, PRow::Presets],
            Paint::Solid(_) => vec![PRow::Kind, PRow::Solid, PRow::Presets],
            Paint::Lin { .. } => vec![PRow::Kind, PRow::Cols, PRow::Split, PRow::Angle, PRow::Presets],
            Paint::Sides(_) => vec![PRow::Kind, PRow::Side(0), PRow::Side(1), PRow::Side(2), PRow::Side(3)],
        }
    }

    /// Éditeur d'une peinture `pk` : type (unie, dégradé, côtés), couleurs, répartition, angle, dégradés prêts.
    fn key_ped(&mut self, k: i32, pk: &'static str, sides: bool, r: &mut usize, c: &mut usize) {
        let mut p = self.paint(pk);
        let rows = Self::ped_rows(&p, side_of(pk).is_some());
        *r = (*r).min(rows.len() - 1);
        let ok = matches!(k, 23 | 66 | 96);
        let kinds = if sides { 3 } else { 2 };
        let row = rows[*r];
        // déplacement vertical : sélection posée sur l'élément logique de la rangée
        if matches!(k, 19 | 20) {
            *r = if k == 19 { r.saturating_sub(1) } else { (*r + 1).min(rows.len() - 1) };
            *c = match rows[*r] {
                PRow::Kind => match p {
                    Paint::Solid(_) => 0,
                    Paint::Lin { .. } => 1,
                    Paint::Sides(_) => 2,
                },
                _ => 0,
            };
            return;
        }
        match row {
            PRow::Kind => {
                let cur: usize = match p {
                    Paint::Solid(_) => 0,
                    Paint::Lin { .. } => 1,
                    Paint::Sides(_) => 2,
                };
                let to = match k {
                    21 => cur.saturating_sub(1),
                    22 => (cur + 1).min(kinds - 1),
                    _ => cur,
                };
                if to != cur {
                    let a = p.first();
                    let old = p.clone();
                    p = match to {
                        _ if self.look.keep[to].is_some() => self.look.keep[to].take().unwrap(),
                        0 => Paint::Solid(a),
                        1 => {
                            let b = if paint::hex(a) == "3ea6ff" { [0.61, 0.35, 1.0, 1.0] } else { [0.24, 0.65, 1.0, 1.0] };
                            let cols = match &p {
                                Paint::Sides(_) => p.cols(),
                                _ => vec![a, b],
                            };
                            let n = cols.len();
                            Paint::Lin { cols, lims: paint::even_lims(n), angle: 90.0 }
                        }
                        // quatre côtés de la couleur actuelle, à changer un par un
                        _ => Paint::sides(|_| Paint::Solid(a)),
                    };
                    self.look.keep[cur] = Some(old);
                    *c = to;
                    self.look.handle = 0;
                    self.put_paint(pk, &p);
                }
            }
            PRow::Solid if ok || k == 22 => self.look.pick = Some(Pick::new(Target::Paint(pk, 0), p.first(), false)),
            PRow::Cols => {
                let n = p.cols().len();
                match k {
                    21 => *c = c.saturating_sub(1),
                    22 => *c = (*c + 1).min(if n < 8 { n } else { n - 1 }),
                    _ if ok && *c < n => {
                        let col = p.cols()[*c];
                        self.look.pick = Some(Pick::new(Target::Paint(pk, *c), col, n > 2));
                    }
                    _ if ok => {
                        // nouvelle couleur au bout : les limites existantes se resserrent à gauche
                        if let Paint::Lin { cols, lims, .. } = &mut p {
                            let last = *cols.last().unwrap();
                            let f = n as f32 / (n + 1) as f32;
                            for l in lims.iter_mut() {
                                *l *= f;
                            }
                            lims.push(f);
                            cols.push(last);
                        }
                        self.put_paint(pk, &p);
                        self.look.pick = Some(Pick::new(Target::Paint(pk, n), p.cols()[n], true));
                    }
                    _ => {}
                }
            }
            PRow::Split => {
                if let Paint::Lin { lims, .. } = &mut p {
                    let n = lims.len();
                    let h = self.look.handle.min(n - 1);
                    match k {
                        21 | 22 => {
                            let lo = if h == 0 { 0.02 } else { lims[h - 1] + 0.02 };
                            let hi = if h + 1 == n { 0.98 } else { lims[h + 1] - 0.02 };
                            let d = if k == 21 { -0.01 } else { 0.01 };
                            lims[h] = ((lims[h] + d) * 100.0).round() / 100.0;
                            lims[h] = lims[h].clamp(lo, hi);
                            self.put_paint(pk, &p);
                        }
                        _ if ok => self.look.handle = (h + 1) % n,
                        _ => {}
                    }
                }
            }
            PRow::Angle => {
                if let Paint::Lin { angle, .. } = &mut p {
                    match k {
                        21 => *angle = (*angle - 15.0).rem_euclid(360.0),
                        22 => *angle = (*angle + 15.0).rem_euclid(360.0),
                        _ => return,
                    }
                    self.put_paint(pk, &p);
                }
            }
            PRow::Presets => match p {
                Paint::Solid(_) => {
                    let n = paint::PRESETS.len();
                    match k {
                        21 => *c = c.saturating_sub(1),
                        22 => *c = (*c + 1).min(n - 1),
                        _ if ok => self.put_paint(pk, &Paint::Solid(paint::PRESETS[(*c).min(n - 1)])),
                        _ => {}
                    }
                }
                _ if ok || k == 22 => {
                    // galerie ouverte sur le dégradé en cours s'il en vient
                    let cur = p.cols();
                    let i = (0..paint::GRAD_PRESETS.len()).find(|i| paint::grad_preset(*i, 90.0).cols() == cur).unwrap_or(0);
                    self.look.gal = Some((pk, i));
                }
                _ => {}
            },
            PRow::Side(i) if ok || k == 22 => self.look_sub(SIDES[i]),
            _ => {}
        }
    }

    /// Galerie des dégradés prêts : OK applique (l'angle choisi est gardé), Retour ferme.
    fn key_gal(&mut self, k: i32) -> bool {
        let Some((pk, i)) = self.look.gal else { return true };
        let n = paint::GRAD_PRESETS.len();
        let to = match k {
            4 | 111 => {
                self.look.gal = None;
                return true;
            }
            19 if i >= GAL => i - GAL,
            20 if i + GAL < n => i + GAL,
            21 if i % GAL > 0 => i - 1,
            22 if i % GAL + 1 < GAL && i + 1 < n => i + 1,
            23 | 66 | 96 => {
                let a = match self.paint(pk) {
                    Paint::Lin { angle, .. } => angle,
                    _ => 90.0,
                };
                self.look.gal = None;
                self.look.handle = 0;
                self.put_paint(pk, &paint::grad_preset(i, a));
                return true;
            }
            _ => i,
        };
        self.look.gal = Some((pk, to));
        true
    }

    /// Ouvre le sélecteur pour la couleur d'une catégorie SponsorBlock.
    pub(super) fn pick_sb(&mut self, cat: &'static str, c: Rgba) {
        self.look.pick = Some(Pick::new(Target::Sb(cat), c, false));
    }

    /// Couleur choisie dans le sélecteur : appliquée aussitôt (aperçu), sauf SponsorBlock (à la fermeture).
    fn pick_apply(&mut self, c: Rgba) {
        let Some(pk) = self.look.pick.as_mut() else { return };
        pk.set_rgb(c);
        if let Target::Paint(k, i) = pk.t.clone() {
            let mut p = self.paint(k);
            p.set_col(i, c);
            self.put_paint(k, &p);
        }
    }

    fn pick_close(&mut self, keep: bool) {
        let Some(pk) = self.look.pick.take() else { return };
        match pk.t {
            Target::Paint(k, i) if !keep => {
                let mut p = self.paint(k);
                p.set_col(i, pk.orig);
                self.put_paint(k, &p);
            }
            Target::Sb(cat) if keep => {
                let (vis, act, _) = self.sb_cfg(cat);
                self.sb_set(cat, vis, act, pk.c);
            }
            _ => {}
        }
    }

    fn key_pick(&mut self, k: i32) -> bool {
        let ok = matches!(k, 23 | 66 | 96);
        let Some(pk) = self.look.pick.as_mut() else { return true };
        // saisie du code : haut / bas changent le chiffre, gauche / droite passent au voisin, chiffres tapés
        if let Some(i) = pk.edit {
            let mut hx: Vec<u8> = paint::hex(pk.c).into_bytes();
            const D: &[u8] = b"0123456789abcdef";
            let cur = D.iter().position(|d| *d == hx[i]).unwrap_or(0);
            let set = |v: usize, hx: &mut Vec<u8>| hx[i] = D[v % 16];
            match k {
                19 => set(cur + 1, &mut hx),
                20 => set(cur + 15, &mut hx),
                21 => pk.edit = Some(i.saturating_sub(1)),
                22 => pk.edit = Some((i + 1).min(5)),
                7..=16 | 144..=153 => {
                    let v = if k <= 16 { k - 7 } else { k - 144 } as usize;
                    set(v, &mut hx);
                    pk.edit = Some((i + 1).min(5));
                }
                _ => {
                    pk.edit = None;
                    return true;
                }
            }
            if let Some(c) = paint::parse_hex(&String::from_utf8_lossy(&hx)) {
                self.pick_apply(c);
            }
            return true;
        }
        let nb = if pk.del { 3 } else { 2 };
        match k {
            4 | 111 => {
                self.pick_close(true);
                return true;
            }
            19 => {
                pk.row = pk.row.saturating_sub(1);
                pk.col = pk.col.min(8);
            }
            20 => {
                pk.row = (pk.row + 1).min(9);
                if pk.row == 9 {
                    pk.col = 0;
                }
            }
            _ => {}
        }
        if matches!(k, 19 | 20) {
            return true;
        }
        let (row, col) = (pk.row, pk.col);
        let (h, s, v, c) = (pk.h, pk.s, pk.v, pk.c);
        match row {
            0 | 1 => match k {
                21 => pk.col = col.saturating_sub(1),
                22 => pk.col = (col + 1).min(8),
                _ if ok => self.pick_apply(paint::PRESETS[row * 9 + col.min(8)]),
                _ => {}
            },
            2..=7 => {
                let d = match k {
                    21 => -1.0,
                    22 => 1.0,
                    _ => return true,
                };
                match row {
                    2 => {
                        let nh = (h + 3.0 * d).rem_euclid(360.0);
                        let c2 = paint::hsv(nh, s, v);
                        self.pick_apply(c2);
                        if let Some(p) = self.look.pick.as_mut() {
                            p.h = nh;
                        }
                    }
                    3 | 4 => {
                        let (ns, nv) = if row == 3 { ((s + 0.02 * d).clamp(0.0, 1.0), v) } else { (s, (v + 0.02 * d).clamp(0.0, 1.0)) };
                        self.pick_apply(paint::hsv(h, ns, nv));
                        if let Some(p) = self.look.pick.as_mut() {
                            (p.h, p.s, p.v) = (h, ns, nv);
                        }
                    }
                    _ => {
                        let mut c2 = c;
                        let i = row - 5;
                        c2[i] = ((c2[i] * 255.0).round() + 5.0 * d).clamp(0.0, 255.0) / 255.0;
                        self.pick_apply(c2);
                    }
                }
            }
            8 if ok => pk.edit = Some(0),
            9 => match k {
                21 => pk.col = col.saturating_sub(1),
                22 => pk.col = (col + 1).min(nb - 1),
                _ if ok => match col {
                    0 => self.pick_close(true),
                    1 => self.pick_close(false),
                    _ => {
                        // retirer cette couleur du dégradé (et la limite voisine)
                        if let Target::Paint(key, i) = pk.t.clone() {
                            self.look.pick = None;
                            let mut p = self.paint(key);
                            if let Paint::Lin { cols, lims, .. } = &mut p {
                                if cols.len() > 2 && i < cols.len() {
                                    cols.remove(i);
                                    lims.remove(i.min(lims.len() - 1));
                                }
                            }
                            self.look.handle = 0;
                            self.look.col = 0;
                            self.look.scol = 0;
                            self.put_paint(key, &p);
                        }
                    }
                },
                _ => {}
            },
            _ => {}
        }
        true
    }

    // ---------- dessin ----------

    /// Rangée : fond (plus clair sélectionnée) et nom à gauche ; renvoie le début de la zone de réglage.
    fn lrow(gl: &mut Gl, cx: f32, y: f32, label: &str, foc: bool) -> f32 {
        gl.rrect(cx - 560.0, y, 1120.0, 72.0, 36.0, if foc { OPT_F } else { OPT });
        gl.text(label, cx - 524.0, y + 46.0, 26, 1, if foc { WHITE } else { FOC }, 320.0);
        cx - 180.0
    }

    /// Pilules de choix dans une rangée (choix actuel plein, cadre blanc dessus si la rangée est sélectionnée).
    fn pills(gl: &mut Gl, x: f32, y: f32, opts: &[&str], cur: usize, foc: bool) {
        let mut px = x;
        for (i, o) in opts.iter().enumerate() {
            let w = gl.measure(o, 24, 1) + 56.0;
            let on = i == cur;
            gl.rrect(px, y + 10.0, w, 52.0, 26.0, if on { FOC } else { [0.27, 0.27, 0.27, 1.0] });
            gl.text(o, px + 28.0, y + 44.0, 24, 1, if on { BLACK } else { FOC }, w);
            if on && foc {
                gl.ring(px - 6.0, y + 4.0, w + 12.0, 64.0, 32.0, 4.0, [1.0, 1.0, 1.0, 0.99]);
            }
            px += w + 16.0;
        }
    }

    /// Aperçu d'une peinture en barre (pastille allongée).
    fn swatch(gl: &mut Gl, x: f32, y: f32, w: f32, h: f32, p: &Paint) {
        gl.rrect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, (h + 4.0) / 2.0, [0.0, 0.0, 0.0, 0.5]);
        gl.paint_rrect(x, y, w, h, h / 2.0, 0.0, p, [x, y, w, h]);
    }

    fn sel_ring(gl: &mut Gl, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        gl.ring(x - 7.0, y - 7.0, w + 14.0, h + 14.0, rad + 7.0, 4.0, [1.0, 1.0, 1.0, 0.99]);
    }

    fn head(gl: &mut Gl, cx: f32, t: &str, d: &str) {
        let tw = gl.measure(t, 40, 2);
        gl.text(t, cx - tw / 2.0, 252.0, 40, 2, FOC, 1200.0);
        let dw = gl.measure(d, 22, 0).min(1150.0);
        gl.text(d, cx - dw / 2.0, 292.0, 22, 0, TXT, 1150.0);
    }

    /// Barre d'exemple : piste, partie lue (60 %), curseur si sélectionnée.
    fn bar_demo(&self, gl: &mut Gl, x: f32, y: f32, w: f32, foc: bool, p: &Paint) {
        let bh = if foc { 12.0 } else { 8.0 };
        let by = y - bh / 2.0;
        gl.rrect(x, by, w, bh, bh / 2.0, TRACK);
        let fx = w * 0.6;
        let gb = if self.bar_full() { [x, by, w, bh] } else { [x, by, fx, bh] };
        gl.paint_rrect(x, by, fx, bh, bh / 2.0, 0.0, p, gb);
        if foc {
            gl.circle(x + fx, y, 14.5, WHITE);
        }
    }

    pub(super) fn draw_look(&self, gl: &mut Gl, cx: f32, id: u8) {
        match id {
            1 => match self.look.sub {
                Some(pk) => {
                    let t = match pk {
                        "bar_in" => "Couleur inactive",
                        "bar_act" => "Couleur active",
                        _ => "Couleur de la barre",
                    };
                    Self::head(gl, cx, t, "Couleur unie ou dégradé : autant de couleurs que voulu, répartition et angle réglables");
                    let p = self.paint(pk);
                    self.bar_demo(gl, cx - 500.0, 350.0, 1000.0, pk == "bar_act", &p);
                    self.draw_ped(gl, cx, 400.0, &p, self.look.srow, self.look.scol, false, false);
                }
                None => self.draw_bar_page(gl, cx),
            },
            2 => {
                match self.look.sub.and_then(side_of) {
                    Some(i) => Self::head(gl, cx, &format!("Cadre des cartes : {}", ["côté haut", "côté droit", "côté bas", "côté gauche"][i]), if i % 2 == 0 { "Couleur unie, ou dégradé de gauche à droite" } else { "Couleur unie, ou dégradé de haut en bas" }),
                    None => Self::head(gl, cx, "Cadre des cartes", "Cadre de la vidéo sélectionnée : couleur unie, dégradé, ou chaque côté à sa façon"),
                }
                // carte d'exemple, avec son cadre (et les décorations du moment)
                let (w, h) = (352.0, 198.0);
                let (x, y) = (cx - w / 2.0, 330.0);
                gl.rrect(x, y, w, h, 16.0, [0.22, 0.22, 0.24, 1.0]);
                gl.icon(ic::PLAY_ARROW, cx, y + h / 2.0, 64, true, [1.0, 1.0, 1.0, 0.6]);
                let p = self.paint("frame");
                let (rx, ry, rw, rh) = (x - 8.5, y - 8.5, w + 17.0, h + 17.0);
                gl.paint_rrect(rx, ry, rw, rh, 24.5, 9.0, &p, [rx, ry, rw, rh]);
                self.deco_demo(gl, x, y, w, h);
                match self.look.sub {
                    Some(k) => self.draw_ped(gl, cx, 580.0, &self.paint(k), self.look.srow, self.look.scol, false, true),
                    None => self.draw_ped(gl, cx, 580.0, &p, self.look.row, self.look.col, true, false),
                }
            }
            // 0 : sélecteur seul (couleurs de SponsorBlock)
            0 => {}
            _ => self.draw_btns_page(gl, cx),
        }
        if self.look.gal.is_some() {
            self.draw_gal(gl, cx);
        }
        if self.look.pick.is_some() {
            self.draw_pick(gl, cx);
        }
    }

    fn draw_bar_page(&self, gl: &mut Gl, cx: f32) {
        Self::head(gl, cx, "Barre de lecture", "Comme YouTube : une couleur barre inactive, une autre quand on la parcourt. Ou une seule couleur");
        let yt = self.bar_mode() != "one";
        if yt {
            gl.text("Inactive", cx - 500.0, 344.0, 22, 1, TXT, 300.0);
            self.bar_demo(gl, cx - 500.0, 368.0, 1000.0, false, &self.paint("bar_in"));
            gl.text("Active (barre parcourue)", cx - 500.0, 420.0, 22, 1, TXT, 400.0);
            self.bar_demo(gl, cx - 500.0, 446.0, 1000.0, true, &self.paint("bar_act"));
        } else {
            self.bar_demo(gl, cx - 500.0, 400.0, 1000.0, false, &self.paint("bar_one"));
        }
        let rows = self.bar_rows();
        let r = self.look.row.min(rows.len() - 1);
        for (i, row) in rows.iter().enumerate() {
            let y = 500.0 + 88.0 * i as f32;
            let foc = i == r && self.set_in && self.look.pick.is_none();
            match row {
                BarRow::Mode => {
                    let x = Self::lrow(gl, cx, y, "Fonctionnement", foc);
                    Self::pills(gl, x, y, &["Comme YouTube", "Couleur unique"], yt as usize ^ 1, foc);
                }
                BarRow::Paint(pk) => {
                    let l = match *pk {
                        "bar_in" => "Couleur inactive",
                        "bar_act" => "Couleur active",
                        _ => "Couleur",
                    };
                    let x = Self::lrow(gl, cx, y, l, foc);
                    Self::swatch(gl, x, y + 20.0, 440.0, 32.0, &self.paint(pk));
                    let t = "Modifier";
                    gl.text(t, x + 470.0, y + 46.0, 24, 1, if foc { WHITE } else { TXT }, 200.0);
                    gl.icon(ic::CHEVRON_RIGHT, x + 690.0, y + 36.0, 34, false, if foc { WHITE } else { TXT });
                    if foc {
                        Self::sel_ring(gl, x, y + 20.0, 440.0, 32.0, 16.0);
                    }
                }
                BarRow::Span => {
                    let x = Self::lrow(gl, cx, y, "Étendue du dégradé", foc);
                    Self::pills(gl, x, y, &["Barre entière", "Partie lue"], !self.bar_full() as usize, foc);
                }
                BarRow::Reset => {
                    let x = Self::lrow(gl, cx, y, "Couleurs de YouTube", foc);
                    let t = "Rétablir";
                    let w = gl.measure(t, 24, 1) + 56.0;
                    gl.rrect(x, y + 10.0, w, 52.0, 26.0, if foc { FOC } else { [0.27, 0.27, 0.27, 1.0] });
                    gl.text(t, x + 28.0, y + 44.0, 24, 1, if foc { BLACK } else { FOC }, w);
                }
            }
        }
        if self.bar_full() {
            gl.text("Barre entière : le dégradé couvre toute la durée, la lecture le dévoile peu à peu.", cx - 524.0, 500.0 + 88.0 * rows.len() as f32 + 20.0, 22, 0, TXT, 1100.0);
        } else {
            gl.text("Partie lue : le dégradé tient toujours dans la partie déjà lue (il se resserre au début).", cx - 524.0, 500.0 + 88.0 * rows.len() as f32 + 20.0, 22, 0, TXT, 1100.0);
        }
    }

    /// Éditeur d'une peinture, rangées à partir de `y0`.
    fn draw_ped(&self, gl: &mut Gl, cx: f32, y0: f32, p: &Paint, r: usize, c: usize, sides: bool, side: bool) {
        let rows = Self::ped_rows(p, side);
        let r = r.min(rows.len() - 1);
        let active = self.set_in && self.look.pick.is_none() && self.look.gal.is_none();
        for (i, row) in rows.iter().enumerate() {
            let y = y0 + 88.0 * i as f32;
            let foc = active && i == r;
            match row {
                PRow::Kind => {
                    let x = Self::lrow(gl, cx, y, "Type", foc);
                    let cur = match p {
                        Paint::Solid(_) => 0,
                        Paint::Lin { .. } => 1,
                        Paint::Sides(_) => 2,
                    };
                    let opts: &[&str] = if sides { &["Couleur unie", "Dégradé", "Par côté"] } else { &["Couleur unie", "Dégradé"] };
                    Self::pills(gl, x, y, opts, cur, foc);
                }
                PRow::Solid => {
                    let x = Self::lrow(gl, cx, y, "Couleur", foc);
                    let col = p.first();
                    gl.circle(x + 26.0, y + 36.0, 24.0, [0.0, 0.0, 0.0, 0.5]);
                    gl.circle(x + 26.0, y + 36.0, 22.0, col);
                    if foc {
                        Self::sel_ring(gl, x + 4.0, y + 14.0, 44.0, 44.0, 22.0);
                    }
                    gl.text(&format!("#{}", paint::hex(col).to_uppercase()), x + 70.0, y + 46.0, 26, 1, FOC, 300.0);
                    gl.text("OK : palette, code, rouge / vert / bleu", x + 260.0, y + 46.0, 22, 0, TXT, 460.0);
                }
                PRow::Cols => {
                    let x = Self::lrow(gl, cx, y, "Couleurs", foc);
                    let cols = p.cols();
                    for (k, col) in cols.iter().enumerate() {
                        let sx = x + 26.0 + 64.0 * k as f32;
                        gl.circle(sx, y + 36.0, 24.0, [0.0, 0.0, 0.0, 0.5]);
                        gl.circle(sx, y + 36.0, 22.0, *col);
                        if foc && c == k {
                            Self::sel_ring(gl, sx - 22.0, y + 14.0, 44.0, 44.0, 22.0);
                        }
                    }
                    if cols.len() < 8 {
                        let sx = x + 26.0 + 64.0 * cols.len() as f32;
                        let on = foc && c >= cols.len();
                        gl.circle(sx, y + 36.0, 22.0, if on { FOC } else { [0.32, 0.32, 0.32, 1.0] });
                        gl.icon(ic::ADD, sx, y + 36.0, 30, false, if on { BLACK } else { FOC });
                    }
                    gl.text("OK : modifier", x + 560.0, y + 46.0, 20, 0, TXT, 180.0);
                }
                PRow::Split => {
                    let x = Self::lrow(gl, cx, y, "Répartition", foc);
                    if let Paint::Lin { cols, lims, .. } = p {
                        self.draw_split(gl, x, y + 12.0, 700.0, 48.0, cols, lims, foc);
                    }
                }
                PRow::Angle => {
                    let x = Self::lrow(gl, cx, y, "Angle", foc);
                    if let Paint::Lin { angle, .. } = p {
                        let a = angle.to_radians();
                        let (ox, oy) = (x + 30.0, y + 36.0);
                        gl.circle(ox, oy, 26.0, [0.3, 0.3, 0.3, 1.0]);
                        let (dx, dy) = (a.sin() * 18.0, -a.cos() * 18.0);
                        gl.line((ox - dx, oy - dy), (ox + dx, oy + dy), 4.0, FOC);
                        gl.circle(ox + dx, oy + dy, 5.0, FOC);
                        let dir = match (angle.round() as i32).rem_euclid(360) {
                            0 => " (vers le haut)",
                            90 => " (de gauche à droite)",
                            180 => " (vers le bas)",
                            270 => " (de droite à gauche)",
                            _ => "",
                        };
                        gl.text(&format!("{}°{dir}", angle.round() as i32), x + 76.0, y + 46.0, 26, 1, FOC, 420.0);
                        if foc {
                            gl.text("◀ ▶ : 15° de plus ou de moins", x + 470.0, y + 46.0, 20, 0, TXT, 260.0);
                        }
                    }
                }
                PRow::Presets => {
                    let x = Self::lrow(gl, cx, y, if matches!(p, Paint::Solid(_)) { "Couleurs prêtes" } else { "Dégradés prêts" }, foc);
                    if matches!(p, Paint::Solid(_)) {
                        for (k, col) in paint::PRESETS.iter().enumerate() {
                            let sx = x + 20.0 + 40.0 * k as f32;
                            gl.circle(sx, y + 36.0, 17.0, [0.0, 0.0, 0.0, 0.5]);
                            gl.circle(sx, y + 36.0, 15.0, *col);
                            if foc && c == k {
                                Self::sel_ring(gl, sx - 15.0, y + 21.0, 30.0, 30.0, 15.0);
                            }
                        }
                    } else {
                        // quelques exemples ; OK ouvre la galerie
                        for (k, i) in [0, 4, 8, 20, 28].iter().enumerate() {
                            let sx = x + 88.0 * k as f32;
                            Self::swatch(gl, sx, y + 20.0, 76.0, 32.0, &paint::grad_preset(*i, 90.0));
                        }
                        let ink = if foc { WHITE } else { TXT };
                        gl.text(&format!("Voir les {}", paint::GRAD_PRESETS.len()), x + 470.0, y + 46.0, 24, 1, ink, 200.0);
                        gl.icon(ic::CHEVRON_RIGHT, x + 690.0, y + 36.0, 34, false, ink);
                    }
                }
                PRow::Side(i) => {
                    let x = Self::lrow(gl, cx, y, SIDE_N[*i], foc);
                    let q = match p {
                        Paint::Sides(s) => s[*i].clone(),
                        q => q.clone(),
                    };
                    Self::swatch(gl, x, y + 20.0, 440.0, 32.0, &q);
                    let ink = if foc { WHITE } else { TXT };
                    gl.text(if matches!(q, Paint::Solid(_)) { "Couleur unie" } else { "Dégradé" }, x + 470.0, y + 46.0, 24, 1, ink, 200.0);
                    gl.icon(ic::CHEVRON_RIGHT, x + 690.0, y + 36.0, 34, false, ink);
                    if foc {
                        Self::sel_ring(gl, x, y + 20.0, 440.0, 32.0, 16.0);
                    }
                }
            }
        }
        // aide de la répartition, sous les rangées
        if let (true, PRow::Split, Paint::Lin { lims, .. }) = (active, rows[r], p) {
            let t = if lims.len() > 1 { "◀ ▶ : déplacer la limite • OK : limite suivante" } else { "◀ ▶ : déplacer la limite" };
            gl.text(t, cx - 524.0, y0 + 88.0 * rows.len() as f32 + 18.0, 22, 0, TXT, 1000.0);
        }
    }

    /// Répartition d'un dégradé : un morceau par couleur (sa part en %, écrite dessus), poignées entre les morceaux.
    fn draw_split(&self, gl: &mut Gl, x: f32, y: f32, w: f32, h: f32, cols: &[Rgba], lims: &[f32], foc: bool) {
        let n = cols.len();
        let mut edges = vec![0.0f32];
        edges.extend_from_slice(lims);
        edges.push(1.0);
        gl.rrect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 14.0, [0.0, 0.0, 0.0, 0.5]);
        for i in 0..n {
            let (a, b) = (x + w * edges[i], x + w * edges[i + 1]);
            gl.rect(a, y, b - a, h, cols[i]);
        }
        for i in 0..n {
            let (a, b) = (x + w * edges[i], x + w * edges[i + 1]);
            let pct = format!("{} %", ((edges[i + 1] - edges[i]) * 100.0).round() as i32);
            let tw = gl.measure(&pct, 20, 1);
            if tw + 8.0 < b - a {
                let lum = 0.3 * cols[i][0] + 0.59 * cols[i][1] + 0.11 * cols[i][2];
                gl.text(&pct, (a + b) / 2.0 - tw / 2.0, y + h / 2.0 + 7.0, 20, 1, if lum > 0.6 { BLACK } else { WHITE }, b - a);
            }
        }
        for (i, l) in lims.iter().enumerate() {
            let hx = x + w * l;
            let sel = foc && i == self.look.handle.min(lims.len() - 1);
            gl.rrect(hx - 4.0, y - 8.0, 8.0, h + 16.0, 4.0, [0.0, 0.0, 0.0, 0.6]);
            gl.rrect(hx - 2.5, y - 6.0, 5.0, h + 12.0, 2.5, WHITE);
            if sel {
                gl.circle(hx, y - 14.0, 9.0, WHITE);
                gl.circle(hx, y + h + 14.0, 9.0, WHITE);
            }
        }
    }

    /// Galerie des dégradés prêts : panneau par-dessus la page, 6 par rangée, nom dessous.
    fn draw_gal(&self, gl: &mut Gl, cx: f32) {
        let Some((_, sel)) = self.look.gal else { return };
        let n = paint::GRAD_PRESETS.len();
        let rows = n.div_ceil(GAL);
        gl.rect(cx - 640.0, 150.0, 1280.0, 930.0, [0.0, 0.0, 0.0, 0.55]);
        let (pw, ph) = (1140.0, 120.0 + 100.0 * rows as f32);
        let (px, py) = (cx - pw / 2.0, 1050.0 - ph);
        gl.rrect(px, py, pw, ph, 32.0, POP);
        gl.text("Dégradés prêts à l'emploi", px + 44.0, py + 62.0, 32, 2, FOC, 700.0);
        for i in 0..n {
            let (x, y) = (px + 44.0 + 180.0 * (i % GAL) as f32, py + 100.0 + 100.0 * (i / GAL) as f32);
            let on = i == sel;
            Self::swatch(gl, x, y, 152.0, 44.0, &paint::grad_preset(i, 90.0));
            if on {
                Self::sel_ring(gl, x, y, 152.0, 44.0, 22.0);
            }
            let name = paint::GRAD_PRESETS[i].0;
            let w = gl.measure(name, 20, on as u8).min(172.0);
            gl.text(name, x + 76.0 - w / 2.0, y + 74.0, 20, on as u8, if on { WHITE } else { TXT }, 174.0);
        }
    }

    fn draw_btns_page(&self, gl: &mut Gl, cx: f32) {
        Self::head(gl, cx, "Boutons du lecteur", "Boutons affichés sous la barre de lecture (lecture / pause reste toujours là)");
        let off: Vec<&str> = self.pref("pbtn_off").split(',').collect();
        let r = self.look.row.min(BTN_KEYS.len() - 1);
        for (i, (_, k, name, icon)) in BTN_KEYS.iter().enumerate() {
            // deux colonnes de 6
            let (col, row) = (i / 6, i % 6);
            let (x, y, w) = (cx - 560.0 + 572.0 * col as f32, 340.0 + 84.0 * row as f32, 548.0);
            let foc = self.set_in && i == r;
            let on = !off.contains(k);
            gl.rrect(x, y, w, 72.0, 36.0, if foc { FOC } else { OPT });
            let ink = if foc { BLACK } else if on { FOC } else { [0.5, 0.5, 0.5, 1.0] };
            gl.icon(*icon, x + 44.0, y + 36.0, 34, false, ink);
            gl.text(name, x + 84.0, y + 46.0, 26, 1, ink, w - 170.0);
            gl.icon(if on { ic::VISIBILITY } else { ic::VISIBILITY_OFF }, x + w - 44.0, y + 36.0, 32, false, ink);
        }
        gl.text("OK : afficher ou masquer • Haut / Bas : bouton suivant (colonne de gauche puis de droite)", cx - 524.0, 870.0, 22, 0, TXT, 1100.0);
    }

    /// Sélecteur de couleur : panneau par-dessus la page.
    fn draw_pick(&self, gl: &mut Gl, cx: f32) {
        let Some(pk) = &self.look.pick else { return };
        gl.rect(cx - 640.0, 150.0, 1280.0, 930.0, [0.0, 0.0, 0.0, 0.55]);
        let (px, py, pw, ph) = (cx - 540.0, 220.0, 1080.0, 830.0);
        gl.rrect(px, py, pw, ph, 32.0, POP);
        // couleur actuelle : grande pastille, code et RVB
        let c = pk.c;
        gl.circle(px + 80.0, py + 70.0, 40.0, [0.0, 0.0, 0.0, 0.5]);
        gl.circle(px + 80.0, py + 70.0, 37.0, c);
        let b = |v: f32| (v * 255.0).round() as i32;
        gl.text(&format!("#{}", paint::hex(c).to_uppercase()), px + 140.0, py + 62.0, 34, 2, FOC, 300.0);
        gl.text(&format!("RVB {}, {}, {}", b(c[0]), b(c[1]), b(c[2])), px + 140.0, py + 98.0, 22, 0, TXT, 400.0);
        gl.circle(px + 560.0, py + 70.0, 26.0, pk.orig);
        gl.text("avant", px + 600.0, py + 78.0, 22, 0, TXT, 120.0);
        let lx = px + 40.0;
        let cx0 = px + 300.0;
        let tw = 640.0;
        let labels = ["Couleurs prêtes", "", "Teinte", "Saturation", "Luminosité", "Rouge", "Vert", "Bleu", "Code", ""];
        for row in 0..10 {
            let y = py + 140.0 + 66.0 * row as f32;
            let foc = pk.row == row;
            if foc && row != 9 {
                gl.rrect(px + 20.0, y, pw - 40.0, 60.0, 30.0, [0.22, 0.22, 0.22, 1.0]);
            }
            gl.text(labels[row], lx, y + 40.0, 24, 1, if foc { WHITE } else { TXT }, 250.0);
            let my = y + 30.0;
            match row {
                0 | 1 => {
                    for k in 0..9 {
                        let col = paint::PRESETS[row * 9 + k];
                        let sx = cx0 + 20.0 + 70.0 * k as f32;
                        gl.circle(sx, my, 22.0, [0.0, 0.0, 0.0, 0.5]);
                        gl.circle(sx, my, 20.0, col);
                        if foc && pk.col == k {
                            Self::sel_ring(gl, sx - 20.0, my - 20.0, 40.0, 40.0, 20.0);
                        }
                    }
                }
                2..=7 => {
                    // piste peinte : arc-en-ciel, ou de la couleur à zéro jusqu'à la couleur au maximum
                    let (track, val, txt) = match row {
                        2 => (Paint::Lin { cols: (0..7).map(|i| paint::hsv(60.0 * i as f32, 1.0, 1.0)).collect(), lims: paint::even_lims(7), angle: 90.0 }, pk.h / 360.0, format!("{}°", pk.h.round() as i32)),
                        3 => (Paint::Lin { cols: vec![paint::hsv(pk.h, 0.0, pk.v), paint::hsv(pk.h, 1.0, pk.v)], lims: vec![0.5], angle: 90.0 }, pk.s, format!("{} %", (pk.s * 100.0).round() as i32)),
                        4 => (Paint::Lin { cols: vec![BLACK, paint::hsv(pk.h, pk.s, 1.0)], lims: vec![0.5], angle: 90.0 }, pk.v, format!("{} %", (pk.v * 100.0).round() as i32)),
                        _ => {
                            let i = row - 5;
                            let (mut a, mut z) = (c, c);
                            a[i] = 0.0;
                            z[i] = 1.0;
                            (Paint::Lin { cols: vec![a, z], lims: vec![0.5], angle: 90.0 }, c[i], format!("{}", b(c[i])))
                        }
                    };
                    let (tx, th) = (cx0, 16.0);
                    gl.paint_rrect(tx, my - th / 2.0, tw, th, th / 2.0, 0.0, &track, [tx, my - th / 2.0, tw, th]);
                    let kx = tx + tw * val.clamp(0.0, 1.0);
                    gl.circle(kx, my, if foc { 16.0 } else { 12.0 }, WHITE);
                    gl.circle(kx, my, if foc { 11.0 } else { 8.0 }, c);
                    gl.text(&txt, tx + tw + 30.0, y + 40.0, 24, 1, if foc { WHITE } else { TXT }, 120.0);
                }
                8 => {
                    gl.text("#", cx0, y + 42.0, 30, 2, FOC, 40.0);
                    let hx = paint::hex(c).to_uppercase();
                    for (k, ch) in hx.chars().enumerate() {
                        let sx = cx0 + 36.0 + 56.0 * k as f32;
                        let ed = pk.edit == Some(k);
                        gl.rrect(sx, y + 6.0, 48.0, 48.0, 10.0, if ed { FOC } else { [0.27, 0.27, 0.27, 1.0] });
                        let s = ch.to_string();
                        let w = gl.measure(&s, 28, 2);
                        gl.text(&s, sx + 24.0 - w / 2.0, y + 41.0, 28, 2, if ed { BLACK } else { FOC }, 48.0);
                    }
                    let help = if pk.edit.is_some() { "Haut / Bas ou chiffres : valeur • ◀ ▶ : chiffre • OK : fini" } else { "OK pour saisir le code" };
                    gl.text(help, cx0 + 380.0, y + 40.0, 20, 0, TXT, 400.0);
                }
                _ => {
                    let names: &[&str] = if pk.del { &["Valider", "Annuler", "Retirer cette couleur"] } else { &["Valider", "Annuler"] };
                    let mut bx = cx0;
                    for (k, n) in names.iter().enumerate() {
                        let w = gl.measure(n, 24, 1) + 64.0;
                        let on = foc && pk.col == k;
                        gl.rrect(bx, y + 4.0, w, 56.0, 28.0, if on { FOC } else { [0.27, 0.27, 0.27, 1.0] });
                        gl.text(n, bx + 32.0, y + 41.0, 24, 1, if on { BLACK } else { FOC }, w);
                        bx += w + 20.0;
                    }
                }
            }
        }
    }
}
