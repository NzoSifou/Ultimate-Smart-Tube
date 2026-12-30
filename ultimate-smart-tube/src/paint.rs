//! Couleurs personnalisées : couleur unie, dégradé (autant de couleurs qu'on veut, répartition et angle réglables)
//! ou une couleur par côté (cadre des cartes). Gardées en texte dans les réglages (synchronisés entre TV) :
//! « ff0033 » (unie), « g90:3ea6ff,9b59ff;30 » (dégradé : angle, couleurs, limites en %), « s:fff,f00,0f0,00f »
//! (côtés haut, droite, bas, gauche).

use crate::gl::Rgba;

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Solid(Rgba),
    /// couleurs, limites entre deux couleurs voisines (0..1, croissantes, n - 1), angle en degrés (90 : de gauche à droite)
    Lin { cols: Vec<Rgba>, lims: Vec<f32>, angle: f32 },
    /// haut, droite, bas, gauche
    Sides([Rgba; 4]),
}

pub fn hex(c: Rgba) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

pub fn parse_hex(s: &str) -> Option<Rgba> {
    let s = s.trim().trim_start_matches('#');
    let s: String = if s.len() == 3 { s.chars().flat_map(|c| [c, c]).collect() } else { s.to_owned() };
    if s.len() != 6 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let h = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
    Some([h(0), h(2), h(4), 1.0])
}

/// Limites réparties régulièrement entre n couleurs.
pub fn even_lims(n: usize) -> Vec<f32> {
    (1..n).map(|i| i as f32 / n as f32).collect()
}

impl Paint {
    pub fn parse(s: &str) -> Option<Paint> {
        let s = s.trim();
        if let Some(r) = s.strip_prefix("s:") {
            let v: Vec<Rgba> = r.split(',').filter_map(parse_hex).collect();
            return (v.len() == 4).then(|| Paint::Sides([v[0], v[1], v[2], v[3]]));
        }
        if let Some(r) = s.strip_prefix('g') {
            let (a, rest) = r.split_once(':')?;
            let angle: f32 = a.parse().ok()?;
            let (c, l) = rest.split_once(';').unwrap_or((rest, ""));
            let cols: Vec<Rgba> = c.split(',').filter_map(parse_hex).collect();
            if cols.len() < 2 {
                return cols.first().map(|c| Paint::Solid(*c));
            }
            let mut lims: Vec<f32> = l.split(',').filter_map(|x| x.parse::<f32>().ok()).map(|x| (x / 100.0).clamp(0.0, 1.0)).collect();
            if lims.len() != cols.len() - 1 || lims.windows(2).any(|w| w[1] <= w[0]) {
                lims = even_lims(cols.len());
            }
            return Some(Paint::Lin { cols, lims, angle });
        }
        parse_hex(s).map(Paint::Solid)
    }

    pub fn to_str(&self) -> String {
        match self {
            Paint::Solid(c) => hex(*c),
            Paint::Lin { cols, lims, angle } => format!(
                "g{}:{};{}",
                angle.round() as i32,
                cols.iter().map(|c| hex(*c)).collect::<Vec<_>>().join(","),
                lims.iter().map(|l| format!("{}", (l * 100.0).round() as i32)).collect::<Vec<_>>().join(",")
            ),
            Paint::Sides(s) => format!("s:{}", s.iter().map(|c| hex(*c)).collect::<Vec<_>>().join(",")),
        }
    }

    /// Couleur moyenne (pastilles, repli) : la première.
    pub fn first(&self) -> Rgba {
        match self {
            Paint::Solid(c) => *c,
            Paint::Lin { cols, .. } => cols[0],
            Paint::Sides(s) => s[0],
        }
    }

    /// Couleurs modifiables (unie : 1 ; dégradé : n ; côtés : 4).
    pub fn cols(&self) -> Vec<Rgba> {
        match self {
            Paint::Solid(c) => vec![*c],
            Paint::Lin { cols, .. } => cols.clone(),
            Paint::Sides(s) => s.to_vec(),
        }
    }

    pub fn set_col(&mut self, i: usize, c: Rgba) {
        match self {
            Paint::Solid(x) => *x = c,
            Paint::Lin { cols, .. } => {
                if let Some(x) = cols.get_mut(i) {
                    *x = c;
                }
            }
            Paint::Sides(s) => {
                if let Some(x) = s.get_mut(i) {
                    *x = c;
                }
            }
        }
    }

    /// Couleur à la position t (0..1) d'un dégradé : couleurs aux extrémités et au milieu de leur part, mélange
    /// à 50/50 sur chaque limite (comme les « color hints » CSS).
    pub fn at(&self, t: f32) -> Rgba {
        match self {
            Paint::Solid(c) => *c,
            Paint::Sides(s) => {
                // pourtour, en partant du haut dans le sens des aiguilles d'une montre ; côtés unis, coins fondus
                let t = t.rem_euclid(1.0);
                let st = [(0.0, 0), (0.07, 0), (0.18, 1), (0.32, 1), (0.43, 2), (0.57, 2), (0.68, 3), (0.82, 3), (0.93, 0), (1.0, 0)];
                for w in st.windows(2) {
                    if t <= w[1].0 {
                        let u = (t - w[0].0) / (w[1].0 - w[0].0).max(1e-4);
                        return lerp(s[w[0].1], s[w[1].1], u);
                    }
                }
                s[0]
            }
            Paint::Lin { cols, lims, .. } => {
                let n = cols.len();
                let t = t.clamp(0.0, 1.0);
                // positions des couleurs
                let pos: Vec<f32> = (0..n)
                    .map(|i| {
                        if i == 0 {
                            0.0
                        } else if i == n - 1 {
                            1.0
                        } else {
                            (lims[i - 1] + lims[i]) / 2.0
                        }
                    })
                    .collect();
                for i in 0..n - 1 {
                    if t <= pos[i + 1] || i == n - 2 {
                        let span = (pos[i + 1] - pos[i]).max(1e-4);
                        let u = ((t - pos[i]) / span).clamp(0.0, 1.0);
                        let h = ((lims[i] - pos[i]) / span).clamp(0.02, 0.98);
                        let w = u.powf(0.5f32.ln() / h.ln());
                        return lerp(cols[i], cols[i + 1], w);
                    }
                }
                cols[n - 1]
            }
        }
    }

    /// Texture 256×1 (RVBA) du dégradé.
    pub fn bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(256 * 4);
        for i in 0..256 {
            let c = self.at(i as f32 / 255.0);
            for k in 0..3 {
                v.push((c[k].clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            v.push(255);
        }
        v
    }
}

pub fn lerp(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

/// TSV → RVB (h 0..360, s et v 0..1).
pub fn hsv(h: f32, s: f32, v: f32) -> Rgba {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m, 1.0]
}

/// RVB → TSV.
pub fn to_hsv(c: Rgba) -> (f32, f32, f32) {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d < 1e-5 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mx > 0.0 { d / mx } else { 0.0 }, mx)
}

/// Couleurs prêtes à choisir (en plus de la palette libre) : 2 rangées de 9.
pub const PRESETS: [Rgba; 18] = [
    [1.0, 1.0, 1.0, 1.0],
    [1.0, 0.0, 0.2, 1.0],
    [1.0, 0.35, 0.7, 1.0],
    [0.62, 0.35, 1.0, 1.0],
    [0.24, 0.6, 1.0, 1.0],
    [0.0, 0.85, 0.85, 1.0],
    [0.15, 0.85, 0.35, 1.0],
    [1.0, 0.85, 0.1, 1.0],
    [1.0, 0.55, 0.1, 1.0],
    [0.6, 0.6, 0.6, 1.0],
    [0.55, 0.0, 0.1, 1.0],
    [0.45, 0.0, 1.0, 1.0],
    [0.01, 0.05, 0.93, 1.0],
    [0.0, 0.56, 0.84, 1.0],
    [0.0, 0.83, 0.0, 1.0],
    [0.8, 0.0, 1.0, 1.0],
    [0.83, 0.69, 0.22, 1.0],
    [0.55, 0.35, 0.2, 1.0],
];

/// Dégradés prêts à choisir (nom, réglage).
pub const GRAD_PRESETS: [(&str, &str); 6] = [
    ("Violet → bleu", "g90:9b59ff,3ea6ff;50"),
    ("Coucher de soleil", "g90:ff3d5a,ff9a3c,ffd34e;33,66"),
    ("Arc-en-ciel", "g90:ff2d55,ff9500,ffcc00,34c759,0a84ff,af52de;17,33,50,67,83"),
    ("Océan", "g90:00c6ff,0072ff;50"),
    ("Néon", "g90:f72585,7209b7,4cc9f0;33,66"),
    ("Or", "g90:b8860b,ffd700,fff3b0;40,75"),
];
