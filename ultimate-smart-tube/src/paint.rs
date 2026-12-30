//! Couleurs personnalisées : couleur unie, dégradé (autant de couleurs qu'on veut, répartition et angle réglables)
//! ou une peinture par côté (cadre des cartes : chaque côté uni ou en dégradé). Gardées en texte dans les réglages (synchronisés entre TV) :
//! « ff0033 » (unie), « g90:3ea6ff,9b59ff;30 » (dégradé : angle, couleurs, limites en %), « s:fff,f00,0f0,00f »
//! (côtés haut, droite, bas, gauche, tous unis), « S:g90:…|ffffff|…|… » (côtés dont un au moins en dégradé).

use crate::gl::Rgba;

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Solid(Rgba),
    /// couleurs, limites entre deux couleurs voisines (0..1, croissantes, n - 1), angle en degrés (90 : de gauche à droite)
    Lin { cols: Vec<Rgba>, lims: Vec<f32>, angle: f32 },
    /// haut, droite, bas, gauche : chacun uni ou en dégradé (de gauche à droite, ou de haut en bas)
    Sides(Box<[Paint; 4]>),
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
    /// Une peinture par côté (0 haut, 1 droite, 2 bas, 3 gauche).
    pub fn sides(f: impl Fn(usize) -> Paint) -> Paint {
        Paint::Sides(Box::new([f(0), f(1), f(2), f(3)]))
    }

    pub fn parse(s: &str) -> Option<Paint> {
        let s = s.trim();
        if let Some(r) = s.strip_prefix("s:") {
            let v: Vec<Rgba> = r.split(',').filter_map(parse_hex).collect();
            return (v.len() == 4).then(|| Paint::sides(|i| Paint::Solid(v[i])));
        }
        if let Some(r) = s.strip_prefix("S:") {
            let v: Vec<Paint> = r.split('|').filter_map(Paint::parse).filter(|p| !matches!(p, Paint::Sides(_))).collect();
            return (v.len() == 4).then(|| Paint::sides(|i| v[i].clone()));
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
            // tous unis : ancienne écriture (lue aussi par les versions d'avant)
            Paint::Sides(s) if s.iter().all(|p| matches!(p, Paint::Solid(_))) => format!("s:{}", s.iter().map(|p| hex(p.first())).collect::<Vec<_>>().join(",")),
            Paint::Sides(s) => format!("S:{}", s.iter().map(|p| p.to_str()).collect::<Vec<_>>().join("|")),
        }
    }

    /// Couleur moyenne (pastilles, repli) : la première.
    pub fn first(&self) -> Rgba {
        match self {
            Paint::Solid(c) => *c,
            Paint::Lin { cols, .. } => cols[0],
            Paint::Sides(s) => s[0].first(),
        }
    }

    /// Couleurs modifiables (unie : 1 ; dégradé : n ; côtés : 4).
    pub fn cols(&self) -> Vec<Rgba> {
        match self {
            Paint::Solid(c) => vec![*c],
            Paint::Lin { cols, .. } => cols.clone(),
            Paint::Sides(s) => s.iter().map(|p| p.first()).collect(),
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
                    *x = Paint::Solid(c);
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
                // pourtour, en tours depuis le milieu du haut, dans le sens des aiguilles d'une montre (angle calculé
                // par le moteur de dessin sur le cadre ramené à un carré) : place le long du côté = tangente
                let t = t.rem_euclid(1.0);
                let side = |i: usize| {
                    let u = ((t - i as f32 * 0.25 + 0.5).rem_euclid(1.0) - 0.5).clamp(-0.125, 0.125);
                    let u = (u * std::f32::consts::TAU).tan();
                    // haut et bas : de gauche à droite ; droite et gauche : de haut en bas
                    s[i].at(if i < 2 { (1.0 + u) / 2.0 } else { (1.0 - u) / 2.0 })
                };
                // coin le plus proche : fondu large entre deux côtés unis, court si l'un est en dégradé
                let k = (t * 4.0 - 0.5).round();
                let (a, b) = ((k as i32).rem_euclid(4) as usize, (k as i32 + 1).rem_euclid(4) as usize);
                let uni = |i: usize| matches!(s[i], Paint::Solid(_));
                let w = if uni(a) && uni(b) { 0.055 } else { 0.02 };
                let d = t - (k + 0.5) / 4.0;
                if d <= -w {
                    side(a)
                } else if d >= w {
                    side(b)
                } else {
                    lerp(side(a), side(b), (d + w) / (2.0 * w))
                }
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

    /// Texture d'une ligne (RVBA) : 256 points, 1024 pour les quatre côtés.
    pub fn bytes(&self) -> Vec<u8> {
        let n = if matches!(self, Paint::Sides(_)) { 1024 } else { 256 };
        let mut v = Vec::with_capacity(n * 4);
        for i in 0..n {
            let c = self.at(i as f32 / (n - 1) as f32);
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

/// Dégradés prêts à choisir (nom, couleurs), par familles : verts, bleus, violets, roses et rouges, chauds, mélanges.
/// Parts égales ; galerie de 6 par rangée.
pub const GRAD_PRESETS: [(&str, &str); 42] = [
    ("Émeraude", "00b09b,96c93d"),
    ("Menthe", "11998e,38ef7d"),
    ("Forêt", "134e5e,71b280"),
    ("Citron vert", "d4fc79,56ab2f"),
    ("Jade", "00f5a0,00d9f5"),
    ("Jungle", "0b6623,2ecc71,d4fc79"),
    ("Printemps", "43e97b,f9f871"),
    ("Matcha", "dce9b0,6a994e"),
    ("Aurore boréale", "00ff87,60efff,9b59ff"),
    ("Trèfle", "0b8a3e,3cdc6e,0b8a3e"),
    ("Lagon", "1de9b6,00b0ff"),
    ("Olive", "3f5c15,b5c334"),
    ("Océan", "00c6ff,0072ff"),
    ("Bleu nuit", "0f2027,2c7da0,a9d6e5"),
    ("Glacier", "e0f7ff,4facfe"),
    ("Saphir", "0f3bd9,5ad1ff"),
    ("Violet → bleu", "9b59ff,3ea6ff"),
    ("Indigo", "4b12a0,7f7fff"),
    ("Lavande", "e0c3fc,8ec5fc"),
    ("Améthyste", "6a11cb,c471f5"),
    ("Galaxie", "0f0c29,7b2ff7,f107a3"),
    ("Néon", "f72585,7209b7,4cc9f0"),
    ("Cyberpunk", "ff00cc,00e5ff"),
    ("Barbe à papa", "ff9a9e,fad0c4,a1c4fd"),
    ("Bonbon", "ff5fa2,ffc3e1"),
    ("Rubis", "7f0620,ff2d55"),
    ("Sakura", "ffd1dc,ff7fa6"),
    ("Pêche", "ff9a76,ffd3a5"),
    ("Coucher de soleil", "ff3d5a,ff9a3c,ffd34e"),
    ("Lave", "8e0e00,ff4e00,ffd000"),
    ("Orange → jaune", "ff7a00,ffe000"),
    ("Mangue", "ff512f,f9d423"),
    ("Or", "b8860b,ffd700,fff3b0"),
    ("Cuivre", "6b3410,d98c5f,f6d1b0"),
    ("Argent", "7f8c99,ffffff,9aa7b5"),
    ("Café", "3e2723,c8a27a"),
    ("Arc-en-ciel", "ff2d55,ff9500,ffcc00,34c759,0a84ff,af52de"),
    ("Pastel", "ffadad,ffd6a5,fdffb6,caffbf,9bf6ff,bdb2ff"),
    ("Tricolore", "2347c5,ffffff,e3202f"),
    ("Noël", "c4101f,ffffff,1b8a3e"),
    ("Citrouille", "2a1a3d,ff7a00,ffd21f"),
    ("Tropical", "ff5e62,ffd34e,2ed8a3"),
];

/// Dégradé prêt n° i, à l'angle voulu.
pub fn grad_preset(i: usize, angle: f32) -> Paint {
    let cols: Vec<Rgba> = GRAD_PRESETS[i.min(GRAD_PRESETS.len() - 1)].1.split(',').filter_map(parse_hex).collect();
    let lims = even_lims(cols.len());
    Paint::Lin { cols, lims, angle }
}
