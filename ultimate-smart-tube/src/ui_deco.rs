//! Décorations festives autour de la carte sélectionnée : une planche par fête (assets/deco, dessinées par
//! tools/deco), choisie d'après la date. Dessinées juste après les cartes de chaque écran (donc sous le menu de
//! gauche et le bandeau du haut) ; elles apparaissent en fondu une fois la carte arrivée à sa place.

use super::St;
use super::yt::{local_ymd, png_tex};
use crate::gl::Gl;
use std::time::{Duration, Instant};

/// Réglage « Décorations festives » : selon la date, aucune, ou une fête en permanence (n° de THEMES + 1).
pub const OPTS: &[(&str, &str)] = &[
    ("Selon la date", "auto"),
    ("Désactivées", "0"),
    ("Toujours Noël", "xmas"),
    ("Toujours Nouvel An", "ny"),
    ("Toujours Épiphanie", "epiph"),
    ("Toujours Nouvel An lunaire", "lunar"),
    ("Toujours Saint-Valentin", "valentin"),
    ("Toujours carnaval", "carnaval"),
    ("Toujours Saint-Patrick", "patrick"),
    ("Toujours poisson d'avril", "avril"),
    ("Toujours Pâques", "paques"),
    ("Toujours 1er mai", "muguet"),
    ("Toujours Fête de la musique", "musique"),
    ("Toujours 14 Juillet", "juillet"),
    ("Toujours Halloween", "halloween"),
];

const XMAS: u8 = 1;
const NY: u8 = 2;
const EPIPH: u8 = 3;
const LUNAR: u8 = 4;
const VALENTIN: u8 = 5;
const CARNAVAL: u8 = 6;
const PATRICK: u8 = 7;
const AVRIL: u8 = 8;
const PAQUES: u8 = 9;
const MUGUET: u8 = 10;
const MUSIQUE: u8 = 11;
const JUILLET: u8 = 12;
const HALLOWEEN: u8 = 13;

/// Planches 360×360 (ordre des constantes ci-dessus).
const SHEETS: [&[u8]; 13] = [
    include_bytes!("../assets/deco/xmas.png"),
    include_bytes!("../assets/deco/ny.png"),
    include_bytes!("../assets/deco/epiph.png"),
    include_bytes!("../assets/deco/lunar.png"),
    include_bytes!("../assets/deco/valentin.png"),
    include_bytes!("../assets/deco/carnaval.png"),
    include_bytes!("../assets/deco/patrick.png"),
    include_bytes!("../assets/deco/avril.png"),
    include_bytes!("../assets/deco/paques.png"),
    include_bytes!("../assets/deco/muguet.png"),
    include_bytes!("../assets/deco/musique.png"),
    include_bytes!("../assets/deco/juillet.png"),
    include_bytes!("../assets/deco/halloween.png"),
];

/// Nouvel An lunaire (mois, jour) de 2026 à 2040 : calendrier luni-solaire, pas de formule simple.
const LUNAR_NY: [(i32, i32); 15] = [(2, 17), (2, 6), (1, 26), (2, 13), (2, 3), (1, 23), (2, 11), (1, 31), (2, 19), (2, 8), (1, 28), (2, 15), (2, 4), (1, 24), (2, 12)];

/// Numéro du jour (calendrier grégorien ; 0 = 1er janvier 1970, un jeudi).
const fn day_no(y: i32, m: i32, d: i32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// Dimanche de Pâques (mois, jour).
const fn easter(y: i32) -> (i32, i32) {
    let (a, b, c) = (y % 19, y / 100, y % 100);
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    (n / 31, n % 31 + 1)
}

/// Fête du jour (0 : aucune).
const fn feast(y: i32, m: i32, d: i32) -> u8 {
    let n = day_no(y, m, d);
    let (em, ed) = easter(y);
    let e = day_no(y, em, ed);
    // premier dimanche après le 1er janvier (2 au 8) : jour de la galette en France ; l'Épiphanie est le 6
    let mut sun = 2;
    while (day_no(y, 1, sun) + 4).rem_euclid(7) != 0 {
        sun += 1;
    }
    let (g0, g1) = if sun < 6 { (sun, 6) } else { (6, sun) };
    let lunar = if y >= 2026 && y <= 2040 {
        let (lm, ld) = LUNAR_NY[(y - 2026) as usize];
        n - day_no(y, lm, ld)
    } else {
        99
    };
    match (m, d) {
        (12, 1..=25) => XMAS,
        (12, 31) | (1, 1) => NY,
        (2, 14) => VALENTIN,
        (1, _) if d >= g0 && d <= g1 => EPIPH,
        // dimanche et lundi de Pâques
        _ if n == e || n == e + 1 => PAQUES,
        // jours gras : du dimanche au Mardi gras (47 jours avant Pâques)
        _ if n >= e - 49 && n <= e - 47 => CARNAVAL,
        // veille du Nouvel An lunaire, et les deux premiers jours
        _ if lunar >= -1 && lunar <= 1 => LUNAR,
        (2, 12 | 13) => VALENTIN,
        (3, 16 | 17) => PATRICK,
        (4, 1) => AVRIL,
        (5, 1) => MUGUET,
        (6, 21) => MUSIQUE,
        (7, 13 | 14) => JUILLET,
        (10, 31) => HALLOWEEN,
        _ => 0,
    }
}

// dates vérifiées à la compilation
const _: () = {
    assert!(day_no(1970, 1, 1) == 0 && day_no(2026, 12, 30) == 20817);
    assert!(matches!(easter(2025), (4, 20)) && matches!(easter(2026), (4, 5)) && matches!(easter(2027), (3, 28)) && matches!(easter(2038), (4, 25)));
    assert!(feast(2026, 12, 30) == 0 && feast(2026, 12, 31) == NY && feast(2027, 1, 1) == NY && feast(2027, 1, 2) == 0);
    // 2027 : dimanche 3 janvier, donc galette du 3 au 6 ; Mardi gras le 9 février ; Pâques les 28 et 29 mars
    assert!(feast(2027, 1, 3) == EPIPH && feast(2027, 1, 6) == EPIPH && feast(2027, 1, 7) == 0);
    assert!(feast(2027, 2, 9) == CARNAVAL && feast(2027, 2, 10) == 0 && feast(2027, 2, 6) == LUNAR && feast(2027, 2, 14) == VALENTIN);
    assert!(feast(2027, 3, 28) == PAQUES && feast(2027, 3, 29) == PAQUES && feast(2027, 3, 30) == 0);
    assert!(feast(2027, 10, 30) == 0 && feast(2027, 10, 31) == HALLOWEEN && feast(2027, 11, 1) == 0 && feast(2027, 12, 26) == 0);
};

/// Fondu d'arrivée : attente (la carte glisse vers sa place), puis apparition (ms).
const WAIT: u64 = 170;
const FADE: u64 = 200;

impl St {
    /// Fête à afficher (0 : aucune), d'après le réglage et la date de la TV.
    fn festive(&self) -> u8 {
        match self.pref("deco") {
            "auto" | "" => {
                let (y, m, d) = local_ymd();
                feast(y, m, d)
            }
            v => OPTS.iter().position(|o| o.1 == v).map_or(0, |i| i.saturating_sub(1) as u8),
        }
    }

    /// Fondu d'arrivée en cours : trames enchaînées.
    pub(super) fn deco_busy(&self) -> bool {
        self.deco_at.borrow().as_ref().is_some_and(|d| d.1.elapsed() < Duration::from_millis(WAIT + FADE + 40))
    }

    /// Décorations de la carte sélectionnée de l'écran (à appeler après ses cartes, avant ce qui passe devant).
    pub(super) fn draw_deco(&self, gl: &mut Gl) {
        let foc = self.foc_card.borrow().clone();
        let kind = if foc.is_some() { self.festive() } else { 0 };
        let (Some((id, x, y, w, h)), true) = (foc, kind > 0) else {
            *self.deco_at.borrow_mut() = None;
            return;
        };
        let mut at = self.deco_at.borrow_mut();
        let t0 = match at.as_ref() {
            Some((i, t)) if *i == id => *t,
            _ => {
                let t = Instant::now();
                *at = Some((id, t));
                t
            }
        };
        drop(at);
        let t = ((t0.elapsed().as_millis() as f32 - WAIT as f32) / FADE as f32).clamp(0.0, 1.0);
        if t > 0.0 {
            self.deco_on(gl, kind, x, y, w, h, t * t * (3.0 - 2.0 * t));
        }
    }

    /// Exemple de la page « Cadre des cartes » : les décorations du moment, sans fondu.
    pub(super) fn deco_demo(&self, gl: &mut Gl, x: f32, y: f32, w: f32, h: f32) {
        let kind = self.festive();
        if kind > 0 {
            self.deco_on(gl, kind, x, y, w, h, 1.0);
        }
    }

    /// Guirlande le long du bord haut (répétée un nombre entier de fois), puis trois coins ; taille selon la carte.
    fn deco_on(&self, gl: &mut Gl, kind: u8, x: f32, y: f32, w: f32, h: f32, a: f32) {
        let (k0, mut tex) = self.deco_tex.get();
        if k0 != kind {
            if tex != 0 {
                gl.tex_free(tex);
            }
            tex = png_tex(gl, SHEETS[kind as usize - 1]);
            self.deco_tex.set((kind, tex));
        }
        if tex == 0 {
            return;
        }
        const S: f32 = 360.0;
        let k = (w / 720.0).powf(0.65).min(1.1);
        let (gx, gw) = (x + 4.0, w - 8.0);
        let n = (gw / (192.0 * k)).round().max(1.0);
        let sw = gw / n;
        for i in 0..n as usize {
            gl.image_rgba_uv(tex, gx + sw * i as f32, y - 4.5 - 12.0 * k, sw, 72.0 * k, [0.5 / S, 0.0, 191.5 / S, 72.0 / S], a);
        }
        // coins : place dans la planche (x, y, l, h), point posé sur le coin de la carte
        for (cx, cy, cw, ch, ax, ay, px, py) in [
            (0.0, 76.0, 176.0, 136.0, 16.0, 30.0, x, y),
            (184.0, 76.0, 176.0, 136.0, 144.0, 40.0, x + w, y),
            (0.0, 216.0, 176.0, 144.0, 16.0, 126.0, x, y + h),
        ] {
            gl.image_rgba_uv(tex, px - ax * k, py - ay * k, cw * k, ch * k, [cx / S, cy / S, (cx + cw) / S, (cy + ch) / S], a);
        }
    }
}
