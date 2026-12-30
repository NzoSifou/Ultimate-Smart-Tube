//! Rendu GPU minimal : EGL + GLES 3, un seul programme, lots de quads, atlas de glyphes.
//! Pas de boucle de rendu : on ne dessine que lorsque l'écran change.
#![allow(non_snake_case, dead_code)]
use core::ffi::{c_char, c_int, c_uint, c_void};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use std::collections::HashMap;
use std::ffi::CString;
use std::ptr::null_mut;

type P = *mut c_void;
#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(d: P) -> P;
    fn eglInitialize(d: P, a: *mut i32, b: *mut i32) -> u32;
    fn eglChooseConfig(d: P, at: *const i32, c: *mut P, n: i32, num: *mut i32) -> u32;
    fn eglCreateContext(d: P, c: P, share: P, at: *const i32) -> P;
    fn eglCreateWindowSurface(d: P, c: P, w: P, at: *const i32) -> P;
    fn eglMakeCurrent(d: P, dr: P, rd: P, ctx: P) -> u32;
    fn eglSwapBuffers(d: P, s: P) -> u32;
    fn eglSwapInterval(d: P, i: i32) -> u32;
    fn eglDestroySurface(d: P, s: P) -> u32;
    fn eglGetError() -> i32;
}
#[link(name = "GLESv3")]
unsafe extern "C" {
    fn glViewport(x: c_int, y: c_int, w: c_int, h: c_int);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(m: c_uint);
    fn glEnable(c: c_uint);
    fn glBlendFunc(s: c_uint, d: c_uint);
    fn glCreateShader(t: c_uint) -> c_uint;
    fn glShaderSource(s: c_uint, n: c_int, src: *const *const c_char, len: *const c_int);
    fn glCompileShader(s: c_uint);
    fn glGetShaderiv(s: c_uint, p: c_uint, o: *mut c_int);
    fn glGetShaderInfoLog(s: c_uint, n: c_int, l: *mut c_int, o: *mut c_char);
    fn glCreateProgram() -> c_uint;
    fn glAttachShader(p: c_uint, s: c_uint);
    fn glLinkProgram(p: c_uint);
    fn glUseProgram(p: c_uint);
    fn glGetUniformLocation(p: c_uint, n: *const c_char) -> c_int;
    fn glUniform1i(l: c_int, v: c_int);
    fn glUniform2f(l: c_int, a: f32, b: f32);
    fn glGenBuffers(n: c_int, b: *mut c_uint);
    fn glBindBuffer(t: c_uint, b: c_uint);
    fn glBufferData(t: c_uint, n: isize, d: *const c_void, u: c_uint);
    fn glVertexAttribPointer(i: c_uint, n: c_int, t: c_uint, norm: u8, stride: c_int, off: *const c_void);
    fn glEnableVertexAttribArray(i: c_uint);
    fn glGenTextures(n: c_int, t: *mut c_uint);
    fn glDeleteTextures(n: c_int, t: *const c_uint);
    fn glBindTexture(t: c_uint, x: c_uint);
    fn glTexParameteri(t: c_uint, p: c_uint, v: c_int);
    fn glTexImage2D(t: c_uint, l: c_int, fi: c_int, w: c_int, h: c_int, b: c_int, f: c_uint, ty: c_uint, d: *const c_void);
    fn glTexSubImage2D(t: c_uint, l: c_int, x: c_int, y: c_int, w: c_int, h: c_int, f: c_uint, ty: c_uint, d: *const c_void);
    fn glPixelStorei(p: c_uint, v: c_int);
    fn glActiveTexture(t: c_uint);
    fn glGenerateMipmap(t: c_uint);
    fn glDrawArrays(m: c_uint, f: c_int, n: c_int);
}

// q = (x local, y local, largeur, hauteur) en pixels, r = (rayon des coins, épaisseur de contour)
// -> coins arrondis, cercles et anneaux calculés par distance signée, sans texture.
const VS: &str = "#version 300 es
layout(location=0) in vec2 p; layout(location=1) in vec2 t; layout(location=2) in vec4 c; layout(location=3) in vec4 q; layout(location=4) in vec2 r;
uniform vec2 s; out vec2 vt; out vec4 vc; out vec4 vq; out vec2 vr;
void main(){ gl_Position=vec4(p.x*2.0/s.x-1.0,1.0-p.y*2.0/s.y,0.0,1.0); vt=t; vc=c; vq=q; vr=r; }";
const FS: &str = "#version 300 es
precision highp float; uniform sampler2D x; uniform int m; in vec2 vt; in vec4 vc; in vec4 vq; in vec2 vr; out vec4 o;
float msk(){ if(vr.x<=0.0 && vr.y<=0.0) return 1.0; vec2 h=vq.zw*0.5; vec2 d=abs(vq.xy-h)-h+vr.x;
 float e=length(max(d,0.0))+min(max(d.x,d.y),0.0)-vr.x; float a=clamp(0.5-e,0.0,1.0); if(vr.y>0.0) a*=clamp(e+vr.y+0.5,0.0,1.0); return a; }
void main(){ float k=msk(); if(m==0) o=vc*k; else if(m==4) o=texture(x,vec2(clamp(vt.x,0.0,1.0),0.5))*vc.a*k; else if(m==5) o=texture(x,vec2(fract(atan(vt.x,-vt.y)/6.2831853),0.5))*vc.a*k; else if(m==1) o=vec4(texture(x,vt).rgb,1.0)*vc.a*k; else if(m==3) o=texture(x,vt)*vc.a*k; else o=vc*texture(x,vt).r; }";

pub type Rgba = [f32; 4];

/// Couleur prémultipliée par son alpha (mélange GL : ONE, ONE_MINUS_SRC_ALPHA).
#[inline]
fn pm(c: Rgba, k: f32) -> Rgba {
    let a = c[3] * k;
    [c[0] * a, c[1] * a, c[2] * a, a]
}

struct Glyph {
    uv: [f32; 4],
    w: f32,
    h: f32,
    xmin: f32,
    ymin: f32,
    adv: f32,
    /// emoji couleur (atlas RGBA) plutôt que glyphe de contour (atlas alpha)
    col: bool,
}

pub struct Gl {
    /// couleur du cadre de sélection (réglage « Couleur d'accent »)
    pub accent: [f32; 4],
    /// cadre de sélection des cartes : couleur unie, dégradé ou une couleur par côté (réglage « Cadre des cartes »)
    pub frame: crate::paint::Paint,
    /// textures des dégradés déjà préparés (réglage → texture)
    grads: HashMap<String, c_uint>,
    dpy: P,
    cfg: P,
    ctx: P,
    surf: P,
    pub w: f32,
    pub h: f32,
    /// opacité globale des prochains dessins (fondus)
    pub alpha: f32,
    /// décalage horizontal de tout ce qui est dessiné (page qui glisse quand le menu s'ouvre)
    pub ox: f32,
    /// décalage vertical de tout ce qui est dessiné (colonne des Paramètres qui défile)
    pub oy: f32,
    prog: c_uint,
    um: c_int,
    us: c_int,
    vbo: c_uint,
    verts: Vec<f32>,
    calls: Vec<(i32, c_uint, i32, i32)>,
    /// 0 Roboto, 1 Roboto Medium, puis secours : CJK, emoji
    fonts: Vec<FontRef<'static>>,
    emoji: Option<usize>,
    catlas: c_uint,
    cx: i32,
    cy: i32,
    crow: i32,
    atlas: c_uint,
    ax: i32,
    ay: i32,
    arow: i32,
    glyphs: HashMap<(char, u16, u8), Glyph, FxBuild>,
    /// tailles de texte déjà vues, et celles dont les caractères courants restent à préparer (index du suivant)
    sizes: std::collections::HashSet<(u16, u8), FxBuild>,
    warm_q: Vec<(u16, u8, usize)>,
    /// mesure : temps passé dans present() (envoi + échange des tampons) à la dernière trame
    pub t_present: std::time::Duration,
}

const AT: i32 = 2048;
/// atlas couleur (emoji, RVBA avec mipmaps) : 1024 suffit
const CAT: i32 = 1024;
/// Caractères préparés d'avance (temps morts) pour chaque taille de texte utilisée : plus de trame lente à la
/// première apparition d'un texte.
const WARM_CHARS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[]^_`abcdefghijklmnopqrstuvwxyz{|}~àâäçéèêëîïôöùûüÿœæÀÂÇÉÈÊËÎÏÔÖÙÛÜŒ…«»’•·–—€°";

/// Hachage rapide (FxHash) pour la table des glyphes : consultée des milliers de fois par trame.
#[derive(Default, Clone, Copy)]
pub struct Fx(u64);
impl std::hash::Hasher for Fx {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
    #[inline]
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.0 = (self.0.rotate_left(5) ^ x as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }
    #[inline]
    fn write_u8(&mut self, x: u8) {
        self.0 = (self.0.rotate_left(5) ^ x as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    #[inline]
    fn write_u16(&mut self, x: u16) {
        self.0 = (self.0.rotate_left(5) ^ x as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    #[inline]
    fn write_u32(&mut self, x: u32) {
        self.0 = (self.0.rotate_left(5) ^ x as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    #[inline]
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    #[inline]
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
}
pub type FxBuild = std::hash::BuildHasherDefault<Fx>;
/// flottants par sommet : position 2, uv 2, couleur 4, local+taille 4, rayon+contour 2
const VF: usize = 14;

unsafe fn shader(t: c_uint, src: &str) -> c_uint {
    unsafe {
        let s = glCreateShader(t);
        let c = CString::new(src).unwrap();
        let p = c.as_ptr();
        glShaderSource(s, 1, &p, null_mut());
        glCompileShader(s);
        let mut ok = 0;
        glGetShaderiv(s, 0x8B81, &mut ok);
        if ok == 0 {
            let mut b = [0 as c_char; 512];
            glGetShaderInfoLog(s, 512, null_mut(), b.as_mut_ptr());
            crate::l!("shader: {}", std::ffi::CStr::from_ptr(b.as_ptr()).to_string_lossy());
        }
        s
    }
}

impl Gl {
    /// Crée le contexte sur une fenêtre (surface translucide : alpha 0 laisse voir la vidéo dessous).
    pub fn new(win: usize, w: i32, h: i32) -> Option<Gl> {
        unsafe {
            let dpy = eglGetDisplay(null_mut());
            eglInitialize(dpy, null_mut(), null_mut());
            let at = [0x3040, 0x40, 0x3033, 4, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3038];
            let (mut cfg, mut n) = (null_mut(), 0);
            if eglChooseConfig(dpy, at.as_ptr(), &mut cfg, 1, &mut n) == 0 || n < 1 {
                crate::l!("eglChooseConfig {:#x}", eglGetError());
                return None;
            }
            let ca = [0x3098, 3, 0x3038];
            let ctx = eglCreateContext(dpy, cfg, null_mut(), ca.as_ptr());
            let surf = eglCreateWindowSurface(dpy, cfg, win as P, [0x3038].as_ptr());
            if ctx.is_null() || surf.is_null() || eglMakeCurrent(dpy, surf, surf, ctx) == 0 {
                crate::l!("egl {:#x}", eglGetError());
                return None;
            }
            eglSwapInterval(dpy, 1);
            let prog = glCreateProgram();
            glAttachShader(prog, shader(0x8B31, VS));
            glAttachShader(prog, shader(0x8B30, FS));
            glLinkProgram(prog);
            glUseProgram(prog);
            let um = glGetUniformLocation(prog, c"m".as_ptr());
            let us = glGetUniformLocation(prog, c"s".as_ptr());
            glUniform1i(glGetUniformLocation(prog, c"x".as_ptr()), 0);
            let mut vbo = 0;
            glGenBuffers(1, &mut vbo);
            glBindBuffer(0x8892, vbo);
            for (i, (n, off)) in [(2, 0), (2, 8), (4, 16), (4, 32), (2, 48)].iter().enumerate() {
                glVertexAttribPointer(i as c_uint, *n, 0x1406, 0, (VF * 4) as c_int, *off as *const c_void);
                glEnableVertexAttribArray(i as c_uint);
            }
            glEnable(0x0BE2);
            glBlendFunc(1, 0x0303); // alpha prémultiplié
            glPixelStorei(0x0CF5, 1);
            // police lue telle quelle (aucune analyse préalable) ; mémoire gardée pour toute la vie du processus
            // polices système projetées en mémoire : rien n'est lu au démarrage, seules les pages utilisées sont chargées
            let font = |p: &str, i: u32| map(p).and_then(|d| FontRef::try_from_slice_and_index(d, i).ok());
            // Roboto : fichiers statiques (Android ≤ 13), sinon Roboto variable (Android 14 : Roboto-Medium et
            // Roboto-Bold n'existent plus, une seule police à graisse réglable), sinon une police de base du système
            let Some(f0) = ["Roboto-Regular.ttf", "RobotoStatic-Regular.ttf", "NotoSans-Regular.ttf", "DroidSans.ttf"].iter().find_map(|n| font(&format!("/system/fonts/{n}"), 0)) else {
                crate::l!("aucune police système utilisable");
                return None;
            };
            let weight = |file: &str, w: f32| {
                font(&format!("/system/fonts/{file}"), 0).or_else(|| {
                    let mut f = font("/system/fonts/Roboto-Regular.ttf", 0)?;
                    use ab_glyph::VariableFont;
                    f.variations().iter().any(|a| &a.tag == b"wght").then(|| {
                        f.set_variation(b"wght", w);
                        f
                    })
                })
            };
            let f1 = weight("Roboto-Medium.ttf", 500.0).unwrap_or_else(|| f0.clone());
            let fb = weight("Roboto-Bold.ttf", 700.0).unwrap_or_else(|| f1.clone());
            let mut atlas = 0;
            glGenTextures(1, &mut atlas);
            glBindTexture(0x0DE1, atlas);
            for (p, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
                glTexParameteri(0x0DE1, p, v);
            }
            glTexImage2D(0x0DE1, 0, 0x8229, AT, AT, 0, 0x1903, 0x1401, null_mut());
            let mut g = Gl {
                accent: [0.945, 0.945, 0.945, 1.0],
                frame: crate::paint::Paint::Solid([0.945, 0.945, 0.945, 1.0]),
                grads: HashMap::new(),
                dpy,
                cfg,
                ctx,
                surf,
                w: 0.0,
                h: 0.0,
                alpha: 1.0,
            ox: 0.0,
                oy: 0.0,
                prog,
                um,
                us,
                vbo,
                verts: Vec::with_capacity(1 << 16),
                calls: Vec::new(),
                // 0 normal, 1 medium, 2 gras, 3 icônes contour, 4 icônes pleines (Material Symbols Rounded, intégrées)
                fonts: vec![
                    f0,
                    f1.clone(),
                    fb,
                    FontRef::try_from_slice(include_bytes!("../fonts/icons-o.ttf")).ok()?,
                    FontRef::try_from_slice(include_bytes!("../fonts/icons-f.ttf")).ok()?,
                ],
                emoji: None,
                catlas: 0,
                cx: 1,
                cy: 1,
                crow: 0,
                atlas,
                ax: 1,
                ay: 1,
                arow: 0,
                glyphs: HashMap::default(),
                sizes: Default::default(),
                warm_q: Vec::new(),
                t_present: std::time::Duration::ZERO,
            };
            // 5 : police à chasse fixe (notes de version), Roboto si absente
            let mono = font("/system/fonts/DroidSansMono.ttf", 0).unwrap_or_else(|| g.fonts[0].clone());
            g.fonts.push(mono);
            if let Some(f) = font("/system/fonts/NotoSansCJK-Regular.ttc", 0) {
                g.fonts.push(f);
            }
            if let Some(f) = font("/system/fonts/NotoColorEmoji.ttf", 0) {
                g.emoji = Some(g.fonts.len());
                g.fonts.push(f);
            }
            glGenTextures(1, &mut g.catlas);
            glBindTexture(0x0DE1, g.catlas);
            for (p, v) in [(0x2801, 0x2703), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
                glTexParameteri(0x0DE1, p, v);
            }
            glTexImage2D(0x0DE1, 0, 0x1908, CAT, CAT, 0, 0x1908, 0x1401, null_mut());
            glGenerateMipmap(0x0DE1);
            g.resize(w, h);
            Some(g)
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.w = w as f32;
        self.h = h as f32;
        unsafe {
            glViewport(0, 0, w, h);
            glUniform2f(self.us, self.w, self.h);
        }
    }

    pub fn destroy(&mut self) {
        unsafe {
            eglMakeCurrent(self.dpy, null_mut(), null_mut(), null_mut());
            eglDestroySurface(self.dpy, self.surf);
        }
    }

    pub fn tex_rgb(&self, w: i32, h: i32, d: &[u8]) -> c_uint {
        let mut t = 0;
        unsafe {
            glGenTextures(1, &mut t);
            glBindTexture(0x0DE1, t);
            for (p, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
                glTexParameteri(0x0DE1, p, v);
            }
            glTexImage2D(0x0DE1, 0, 0x1907, w, h, 0, 0x1907, 0x1401, d.as_ptr() as _);
        }
        t
    }

    /// Image RVBA (alpha prémultiplié), lissée.
    pub fn tex_rgba(&self, w: i32, h: i32, d: &[u8]) -> c_uint {
        let mut t = 0;
        unsafe {
            glGenTextures(1, &mut t);
            glBindTexture(0x0DE1, t);
            for (p, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
                glTexParameteri(0x0DE1, p, v);
            }
            glTexImage2D(0x0DE1, 0, 0x1908, w, h, 0, 0x1908, 0x1401, d.as_ptr() as _);
        }
        t
    }

    pub fn tex_free(&self, t: c_uint) {
        unsafe { glDeleteTextures(1, &t) };
    }

    fn call(&mut self, mode: i32, tex: c_uint, st: i32, n: i32) {
        match self.calls.last_mut() {
            Some(l) if l.0 == mode && l.1 == tex && l.2 + l.3 == st => l.3 += n,
            _ => self.calls.push((mode, tex, st, n)),
        }
    }

    /// Quad générique : couleurs haut/bas (dégradé vertical), coins arrondis `rad`, contour `stroke` (0 = plein).
    fn quad2(&mut self, mode: i32, tex: c_uint, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], ct: Rgba, cb: Rgba, rad: f32, stroke: f32) {
        let (x, y) = (x + self.ox, y + self.oy);
        let (ct, cb) = if mode == 1 { ([ct[3] * self.alpha; 4], [cb[3] * self.alpha; 4]) } else { (pm(ct, self.alpha), pm(cb, self.alpha)) };
        let st = (self.verts.len() / VF) as i32;
        let (x1, y1) = (x + w, y + h);
        for (px, py, u, v, lx, ly, c) in [
            (x, y, uv[0], uv[1], 0.0, 0.0, ct),
            (x1, y, uv[2], uv[1], w, 0.0, ct),
            (x, y1, uv[0], uv[3], 0.0, h, cb),
            (x1, y, uv[2], uv[1], w, 0.0, ct),
            (x1, y1, uv[2], uv[3], w, h, cb),
            (x, y1, uv[0], uv[3], 0.0, h, cb),
        ] {
            self.verts.extend_from_slice(&[px, py, u, v, c[0], c[1], c[2], c[3], lx, ly, w, h, rad, stroke]);
        }
        self.call(mode, tex, st, 6);
    }

    /// Dégradé horizontal (couleur `l` à gauche, `r` à droite).
    pub fn hgrad(&mut self, x: f32, y: f32, w: f32, h: f32, l: Rgba, r: Rgba) {
        let (cl, cr) = (pm(l, self.alpha), pm(r, self.alpha));
        let st = (self.verts.len() / VF) as i32;
        let (x1, y1) = (x + w, y + h);
        for (px, py, lx, ly, c) in [(x, y, 0.0, 0.0, cl), (x1, y, w, 0.0, cr), (x, y1, 0.0, h, cl), (x1, y, w, 0.0, cr), (x1, y1, w, h, cr), (x, y1, 0.0, h, cl)] {
            self.verts.extend_from_slice(&[px, py, 0.0, 0.0, c[0], c[1], c[2], c[3], lx, ly, w, h, 0.0, 0.0]);
        }
        self.call(0, 0, st, 6);
    }

    fn quad(&mut self, mode: i32, tex: c_uint, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], c: Rgba) {
        self.quad2(mode, tex, x, y, w, h, uv, c, c, 0.0, 0.0);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        self.quad(0, 0, x, y, w, h, [0.0; 4], c);
    }

    /// Rectangle à coins arrondis (rad = h/2 : pilule ; carré + rad = côté/2 : cercle).
    /// Bouton sélectionné (blanc opaque, rond ou en pilule, de 44 à 130 px de haut ; pas les petits curseurs) : halo blanc autour, partout
    /// dans l'appli (les cartes, entrées de menu et touches du clavier, aux coins moins arrondis, n'en ont pas).
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32, c: Rgba) {
        if c[3] >= 0.99 && c[0].min(c[1]).min(c[2]) >= 0.9 && (44.0..=130.0).contains(&h) && rad >= h / 2.0 - 0.5 && w >= h - 0.5 {
            self.halo(x, y, w, h, rad);
        }
        self.quad2(0, 0, x, y, w, h, [0.0; 4], c, c, rad, 0.0);
    }

    /// Morceau (x, y, w, h) d'un rectangle arrondi plus grand (bx, by, bw, bh, rad) : suit ses coins (barre de
    /// visionnage en bas d'une miniature arrondie).
    pub fn rrect_part(&mut self, x: f32, y: f32, w: f32, h: f32, bx: f32, by: f32, bw: f32, bh: f32, rad: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let c = pm(c, self.alpha);
        let st = (self.verts.len() / VF) as i32;
        let (lx0, ly0) = (x - bx, y - by);
        let y = y + self.oy;
        let (gx, x1, y1) = (x + self.ox, x + w, y + h);
        for (px, py, lx, ly) in [(gx, y, lx0, ly0), (x1 + self.ox, y, lx0 + w, ly0), (gx, y1, lx0, ly0 + h), (x1 + self.ox, y, lx0 + w, ly0), (x1 + self.ox, y1, lx0 + w, ly0 + h), (gx, y1, lx0, ly0 + h)] {
            self.verts.extend_from_slice(&[px, py, 0.0, 0.0, c[0], c[1], c[2], c[3], lx, ly, bw, bh, rad, 0.0]);
        }
        self.call(0, 0, st, 6);
    }

    /// Anneau (contour arrondi) d'épaisseur `t`, tracé à l'intérieur du rectangle donné.
    /// Halo blanc léger autour d'un bouton blanc sélectionné (appli TV, mesuré sur le bouton lecture : +16 de
    /// luminosité au bord, soit du blanc à ~7 %, qui s'éteint en ~35 px). Douze anneaux de 3 px.
    pub fn halo(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        for i in 0..12 {
            let d = 3.0 * i as f32;
            let a = 0.072 * (1.0 - (d + 1.5) / 36.0).powf(1.6);
            let o = d + 3.0;
            self.ring(x - o, y - o, w + 2.0 * o, h + 2.0 * o, rad + o, 3.0, [1.0, 1.0, 1.0, a]);
        }
    }

    pub fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32, t: f32, c: Rgba) {
        // cadre de sélection (9 px, blanc) : couleurs choisies dans les réglages (unie, dégradé, une par côté)
        if t == 9.0 && c[3] >= 0.99 && c[0].min(c[1]).min(c[2]) >= 0.9 {
            if !matches!(self.frame, crate::paint::Paint::Solid(_)) {
                let p = self.frame.clone();
                return self.paint_rrect(x, y, w, h, rad, t, &p, [x, y, w, h]);
            }
            let c = self.accent;
            return self.quad2(0, 0, x, y, w, h, [0.0; 4], c, c, rad, t);
        }
        self.quad2(0, 0, x, y, w, h, [0.0; 4], c, c, rad, t);
    }

    /// Texture d'un dégradé (préparée une fois ; au-delà de 48, toutes refaites à la demande).
    fn grad_tex(&mut self, p: &crate::paint::Paint) -> c_uint {
        let k = p.to_str();
        if let Some(t) = self.grads.get(&k) {
            return *t;
        }
        if self.grads.len() >= 48 {
            for (_, t) in self.grads.drain() {
                unsafe { glDeleteTextures(1, &t) };
            }
        }
        let b = p.bytes();
        let t = self.tex_rgba((b.len() / 4) as i32, 1, &b);
        self.grads.insert(k, t);
        t
    }

    /// Rectangle arrondi (ou contour d'épaisseur `stroke`) peint : couleur unie, dégradé dont l'étendue est le
    /// rectangle `gb` (x, y, l, h : la barre entière quand on n'en dessine qu'un morceau), ou une couleur par côté
    /// autour du centre de `gb`.
    pub fn paint_rrect(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32, stroke: f32, p: &crate::paint::Paint, gb: [f32; 4]) {
        use crate::paint::Paint;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let (mode, uv): (i32, Box<dyn Fn(f32, f32) -> (f32, f32)>) = match p {
            Paint::Solid(c) => return self.quad2(0, 0, x, y, w, h, [0.0; 4], *c, *c, rad, stroke),
            Paint::Lin { angle, .. } => {
                let a = angle.to_radians();
                let (dx, dy) = (a.sin(), -a.cos());
                let (cx, cy) = (gb[0] + gb[2] / 2.0, gb[1] + gb[3] / 2.0);
                let e = (dx.abs() * gb[2] / 2.0 + dy.abs() * gb[3] / 2.0).max(0.5);
                (4, Box::new(move |px, py| (0.5 + ((px - cx) * dx + (py - cy) * dy) / (2.0 * e), 0.0)))
            }
            Paint::Sides(_) => {
                let (cx, cy) = (gb[0] + gb[2] / 2.0, gb[1] + gb[3] / 2.0);
                // coins vers les diagonales du rectangle : écart normalisé (un côté = un quart du tour)
                let (hw, hh) = ((gb[2] / 2.0).max(1.0), (gb[3] / 2.0).max(1.0));
                (5, Box::new(move |px, py| ((px - cx) / hw, (py - cy) / hh)))
            }
        };
        let tex = self.grad_tex(p);
        let c = pm([1.0; 4], self.alpha);
        let st = (self.verts.len() / VF) as i32;
        let (x0, y0) = (x + self.ox, y + self.oy);
        let (x1, y1) = (x0 + w, y0 + h);
        for (px, py, lx, ly, ax, ay) in [
            (x0, y0, 0.0, 0.0, x, y),
            (x1, y0, w, 0.0, x + w, y),
            (x0, y1, 0.0, h, x, y + h),
            (x1, y0, w, 0.0, x + w, y),
            (x1, y1, w, h, x + w, y + h),
            (x0, y1, 0.0, h, x, y + h),
        ] {
            let (u, v) = uv(ax, ay);
            self.verts.extend_from_slice(&[px, py, u, v, c[0], c[1], c[2], c[3], lx, ly, w, h, rad, stroke]);
        }
        self.call(mode, tex, st, 6);
    }

    /// Découpe arrondie : la zone devient transparente (aperçu vidéo sous l'interface).
    pub fn punch(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        self.quad2(9, 0, x, y, w, h, [0.0; 4], [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0], rad, 0.0);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgba) {
        self.rrect(cx - r, cy - r, 2.0 * r, 2.0 * r, r, c);
    }

    /// Dégradé vertical (voiles du lecteur).
    pub fn grad(&mut self, x: f32, y: f32, w: f32, h: f32, top: Rgba, bot: Rgba) {
        self.quad2(0, 0, x, y, w, h, [0.0; 4], top, bot, 0.0, 0.0);
    }

    pub fn tri(&mut self, a: (f32, f32), b: (f32, f32), c3: (f32, f32), c: Rgba) {
        let c = pm(c, self.alpha);
        let st = (self.verts.len() / VF) as i32;
        for (px, py) in [a, b, c3] {
            self.verts.extend_from_slice(&[px, py, 0.0, 0.0, c[0], c[1], c[2], c[3], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        }
        self.call(0, 0, st, 3);
    }

    /// Segment épais (deux triangles), pour les pictogrammes.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), t: f32, c: Rgba) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(0.001);
        let (nx, ny) = (-dy / l * t / 2.0, dx / l * t / 2.0);
        let (p0, p1, p2, p3) = ((a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny));
        self.tri(p0, p1, p2, c);
        self.tri(p0, p2, p3, c);
    }

    /// Image avec transparence (RVBA prémultipliée : icônes).
    pub fn image_rgba(&mut self, t: c_uint, x: f32, y: f32, w: f32, h: f32, a: f32) {
        self.quad(3, t, x, y, w, h, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, a]);
    }

    /// Partie `uv` d'une image à fond transparent (planche des décorations).
    pub fn image_rgba_uv(&mut self, t: c_uint, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], a: f32) {
        self.quad(3, t, x, y, w, h, uv, [1.0, 1.0, 1.0, a]);
    }

    pub fn image(&mut self, t: c_uint, x: f32, y: f32, w: f32, h: f32, a: f32) {
        self.quad(1, t, x, y, w, h, [0.0, 0.0, 1.0, 1.0], [a, a, a, a]);
    }

    /// Image aux coins arrondis (miniatures).
    /// Partie `uv` (u0, v0, u1, v1) d'une image (planche de miniatures).
    pub fn rimage_uv(&mut self, t: c_uint, x: f32, y: f32, w: f32, h: f32, rad: f32, uv: [f32; 4]) {
        self.quad2(1, t, x, y, w, h, uv, [1.0; 4], [1.0; 4], rad, 0.0);
    }

    /// Morceau (x, y, w, h) d'une image qui suit les coins d'un rectangle arrondi plus grand (bx, by, bw, bh) :
    /// mosaïque 2×2 d'une playlist, coins extérieurs arrondis seulement.
    pub fn rimage_part(&mut self, t: c_uint, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], bx: f32, by: f32, bw: f32, bh: f32, rad: f32) {
        let c = [self.alpha; 4];
        let st = (self.verts.len() / VF) as i32;
        let (lx0, ly0) = (x - bx, y - by);
        let (x, y) = (x + self.ox, y + self.oy);
        let (x1, y1) = (x + w, y + h);
        for (px, py, u, v, lx, ly) in [
            (x, y, uv[0], uv[1], lx0, ly0),
            (x1, y, uv[2], uv[1], lx0 + w, ly0),
            (x, y1, uv[0], uv[3], lx0, ly0 + h),
            (x1, y, uv[2], uv[1], lx0 + w, ly0),
            (x1, y1, uv[2], uv[3], lx0 + w, ly0 + h),
            (x, y1, uv[0], uv[3], lx0, ly0 + h),
        ] {
            self.verts.extend_from_slice(&[px, py, u, v, c[0], c[1], c[2], c[3], lx, ly, bw, bh, rad, 0.0]);
        }
        self.call(1, t, st, 6);
    }

    pub fn rimage(&mut self, t: c_uint, x: f32, y: f32, w: f32, h: f32, rad: f32, a: f32) {
        self.quad2(1, t, x, y, w, h, [0.0, 0.0, 1.0, 1.0], [a; 4], [a; 4], rad, 0.0);
    }

    /// Emoji couleur (image PNG embarquée dans la police) -> atlas couleur avec mipmaps (net à toute taille).
    fn color_glyph(&mut self, data: &[u8], ppem: f32, px: u16, adv_px: f32) -> Option<Glyph> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(data));
        dec.set_transformations(png::Transformations::EXPAND);
        let mut rd = dec.read_info().ok()?;
        let mut buf = vec![0u8; rd.output_buffer_size()];
        let info = rd.next_frame(&mut buf).ok()?;
        let (iw, ih) = (info.width as i32, info.height as i32);
        let n = (iw * ih) as usize;
        let mut rgba = Vec::with_capacity(n * 4);
        for i in 0..n {
            let (r, g, b, a) = match info.color_type {
                png::ColorType::Rgba => (buf[i * 4], buf[i * 4 + 1], buf[i * 4 + 2], buf[i * 4 + 3]),
                png::ColorType::Rgb => (buf[i * 3], buf[i * 3 + 1], buf[i * 3 + 2], 255),
                png::ColorType::GrayscaleAlpha => (buf[i * 2], buf[i * 2], buf[i * 2], buf[i * 2 + 1]),
                _ => (buf[i], buf[i], buf[i], 255),
            };
            let m = |c: u8| ((c as u32 * a as u32 + 127) / 255) as u8; // alpha prémultiplié
            rgba.extend_from_slice(&[m(r), m(g), m(b), a]);
        }
        if self.cx + iw + 2 > CAT {
            self.cx = 1;
            self.cy += self.crow + 2;
            self.crow = 0;
        }
        if self.cy + ih + 2 > CAT {
            self.glyphs.clear();
            (self.cx, self.cy, self.crow) = (1, 1, 0);
        }
        unsafe {
            glBindTexture(0x0DE1, self.catlas);
            glPixelStorei(0x0CF5, 4);
            glTexSubImage2D(0x0DE1, 0, self.cx, self.cy, iw, ih, 0x1908, 0x1401, rgba.as_ptr() as _);
            glPixelStorei(0x0CF5, 1);
            glGenerateMipmap(0x0DE1);
        }
        let s = CAT as f32;
        let k = px as f32 * 1.15 / ppem; // à l'œil : un emoji un peu plus grand que les lettres, comme Android
        let g = Glyph {
            uv: [self.cx as f32 / s, self.cy as f32 / s, (self.cx + iw) as f32 / s, (self.cy + ih) as f32 / s],
            w: iw as f32 * k,
            h: ih as f32 * k,
            xmin: 0.0,
            ymin: -(ih as f32 * k) * 0.86,
            adv: adv_px.max(iw as f32 * k) + px as f32 * 0.08,
            col: true,
        };
        self.cx += iw + 2;
        self.crow = self.crow.max(ih);
        Some(g)
    }

    /// Prépare quelques caractères courants des tailles de texte vues (pendant les temps morts, `budget` au plus).
    /// Renvoie vrai s'il en reste à préparer.
    pub fn warm_glyphs(&mut self, budget: std::time::Duration) -> bool {
        let t0 = std::time::Instant::now();
        while let Some(&(px, f, i)) = self.warm_q.last() {
            if t0.elapsed() >= budget {
                return true;
            }
            match WARM_CHARS.chars().nth(i) {
                Some(ch) => {
                    let _ = self.glyph(ch, px, f);
                    if let Some(l) = self.warm_q.last_mut() {
                        l.2 += 1;
                    }
                }
                None => {
                    self.warm_q.pop();
                }
            }
        }
        false
    }

    fn glyph(&mut self, ch: char, px: u16, f: u8) -> Option<&Glyph> {
        let k = (ch, px, f);
        if !self.glyphs.contains_key(&k) {
            if self.sizes.insert((px, f)) {
                self.warm_q.push((px, f, 0));
            }
            let cp = ch as u32;
            // sélecteurs de variante, liants (ZWJ…), modificateurs de teinte : invisibles (pas de mise en forme complexe)
            if matches!(cp, 0xFE0E | 0xFE0F | 0x200B..=0x200D | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F) {
                self.glyphs.insert(k, Glyph { uv: [0.0; 4], w: 0.0, h: 0.0, xmin: 0.0, ymin: 0.0, adv: 0.0, col: false });
                return self.glyphs.get(&k);
            }
            // police demandée, sinon CJK, sinon emoji
            let mut fi = f as usize;
            if self.fonts[fi].glyph_id(ch).0 == 0 && !ch.is_whitespace() {
                fi = (6..self.fonts.len()).find(|&i| self.fonts[i].glyph_id(ch).0 != 0)?;
            }
            let font = self.fonts[fi].clone(); // FontRef : simple référence vers les données projetées
            let id = font.glyph_id(ch);
            // taille en pixels par em (comme une taille de police CSS)
            let sc = PxScale::from(px as f32 * font.height_unscaled() / font.units_per_em().unwrap_or(2048.0));
            if Some(fi) == self.emoji {
                let adv = font.as_scaled(sc).h_advance(id);
                if let Some(img) = font.glyph_raster_image2(id, 136) {
                    let (data, ppem) = (img.data, img.pixels_per_em as f32);
                    if let Some(g) = self.color_glyph(data, ppem, px, adv) {
                        self.glyphs.insert(k, g);
                    }
                    return self.glyphs.get(&k);
                }
            }
            let font = &self.fonts[fi];
            let adv = font.as_scaled(sc).h_advance(id);
            let (mut gw, mut gh, mut ox, mut oy, mut bmp) = (0i32, 0i32, 0.0f32, 0.0f32, Vec::new());
            if let Some(og) = font.outline_glyph(id.with_scale_and_position(sc, point(0.0, 0.0))) {
                let b = og.px_bounds();
                (gw, gh, ox, oy) = (b.width() as i32, b.height() as i32, b.min.x, b.min.y);
                bmp = vec![0u8; (gw * gh) as usize];
                og.draw(|x, y, c| {
                    if let Some(p) = bmp.get_mut((y as i32 * gw + x as i32) as usize) {
                        *p = (c * 255.0) as u8;
                    }
                });
            }
            if self.ax + gw + 1 > AT {
                self.ax = 1;
                self.ay += self.arow + 1;
                self.arow = 0;
            }
            if self.ay + gh + 1 > AT {
                // atlas plein : on repart de zéro (rare)
                self.glyphs.clear();
                self.ax = 1;
                self.ay = 1;
                self.arow = 0;
            }
            if gw > 0 && gh > 0 {
                unsafe {
                    glBindTexture(0x0DE1, self.atlas);
                    glTexSubImage2D(0x0DE1, 0, self.ax, self.ay, gw, gh, 0x1903, 0x1401, bmp.as_ptr() as _);
                }
            }
            let s = AT as f32;
            let g = Glyph {
                uv: [self.ax as f32 / s, self.ay as f32 / s, (self.ax + gw) as f32 / s, (self.ay + gh) as f32 / s],
                w: gw as f32,
                h: gh as f32,
                xmin: ox,
                ymin: oy,
                adv,
                col: false,
            };
            self.ax += gw + 1;
            self.arow = self.arow.max(gh);
            self.glyphs.insert(k, g);
        }
        self.glyphs.get(&k)
    }

    /// Icône Material (code `cp` de `ic`), centrée sur (cx, cy), `px` = taille de la boîte (24 dp × 1,5 = 36 px).
    pub fn icon(&mut self, cp: u32, cx: f32, cy: f32, px: u16, fill: bool, c: Rgba) {
        let Some(ch) = char::from_u32(cp) else { return };
        let f = if fill { 4 } else { 3 };
        let Some(g) = self.glyph(ch, px, f) else { return };
        let (gw, gh, gx, gy, uv) = (g.w, g.h, g.xmin, g.ymin, g.uv);
        if gw > 0.0 {
            // boîte de l'icône : 960 unités au-dessus de la ligne de base
            let (x, by) = ((cx - px as f32 / 2.0).round(), (cy + px as f32 / 2.0).round());
            let a = self.atlas;
            self.quad(2, a, x + gx.round(), by + gy.round(), gw, gh, uv, c);
        }
    }

    /// Largeur d'un texte.
    pub fn measure(&mut self, s: &str, px: u16, f: u8) -> f32 {
        s.chars().map(|c| self.glyph(c, px, f).map_or(0.0, |g| g.adv)).sum()
    }

    /// Dessine un texte sur la ligne de base `by`, tronqué avec « … » au-delà de `max_w`. Renvoie la largeur.
    pub fn text(&mut self, s: &str, x: f32, by: f32, px: u16, f: u8, c: Rgba, max_w: f32) -> f32 {
        let ell = self.measure("…", px, f);
        let full = self.measure(s, px, f);
        let mut cx = x;
        for ch in s.chars() {
            let Some(g) = self.glyph(ch, px, f) else { continue };
            let (adv, gw, gh, gx, gy, uv, col) = (g.adv, g.w, g.h, g.xmin, g.ymin, g.uv, g.col);
            if full > max_w && cx + adv > x + max_w - ell {
                let Some(e) = self.glyph('…', px, f) else { break };
                let (ew, eh, ex, ey, euv) = (e.w, e.h, e.xmin, e.ymin, e.uv);
                let a = self.atlas;
                self.quad(2, a, (cx + ex).round(), (by + ey).round(), ew, eh, euv, c);
                return cx + ell - x;
            }
            if gw > 0.0 {
                let (m, a) = if col { (3, self.catlas) } else { (2, self.atlas) };
                self.quad(m, a, (cx + gx).round(), (by + gy).round(), gw, gh, uv, if col { [1.0, 1.0, 1.0, c[3]] } else { c });
            }
            cx += adv;
        }
        cx - x
    }

    /// Texte sur au plus `lines` lignes (coupure aux espaces), la dernière tronquée. Renvoie le nombre de lignes.
    pub fn text_wrap(&mut self, s: &str, x: f32, by: f32, lh: f32, px: u16, f: u8, c: Rgba, max_w: f32, lines: usize) -> usize {
        // mots (position de début et de fin dans `s`) et leurs largeurs, mesurés une seule fois
        // espaces en trop (début, fin, doubles) ignorés : un « mot vide » en fin de titre passait seul sur une
        // 2e ligne invisible (titre d'une ligne affiché comme s'il en prenait deux)
        let s = s.trim();
        let sp = self.measure(" ", px, f);
        let mut words: Vec<(usize, usize, f32)> = Vec::with_capacity(16);
        let mut st = 0;
        for (i, ch) in s.char_indices().chain(std::iter::once((s.len(), ' '))) {
            if ch.is_whitespace() {
                if i > st {
                    let w = self.measure(&s[st..i], px, f);
                    words.push((st, i, w));
                }
                st = i + ch.len_utf8();
            }
        }
        let (mut i, mut ln) = (0, 0);
        while i < words.len() && ln < lines {
            // ligne : mots tant que la largeur cumulée tient (la dernière, comme l'appli TV, coupée au dernier mot
            // entier, sans « … » ; un seul mot trop long garde les points de suspension)
            let mut w = words[i].2;
            let mut j = i + 1;
            while j < words.len() && w + sp + words[j].2 <= max_w {
                w += sp + words[j].2;
                j += 1;
            }
            // reste fait seulement d'emoji / ponctuation (« ⚠️ », « ! ») et court : gardé au bout de cette ligne
            // (seul sur une 2e ligne, il décalait tout ce qui suit d'une ligne pour presque rien)
            let mut extra = 0.0;
            if j < words.len() {
                let rest: f32 = words[j..].iter().map(|x| sp + x.2).sum();
                if rest <= px as f32 * 2.5 && words[j..].iter().all(|x| !s[x.0..x.1].chars().any(char::is_alphanumeric)) {
                    extra = rest;
                    j = words.len();
                }
            }
            let line = &s[words[i].0..words[j - 1].1];
            self.text(line, x, by + lh * ln as f32, px, f, c, max_w + extra);
            ln += 1;
            if ln == lines {
                return ln;
            }
            i = j;
        }
        ln
    }

    /// Envoie la trame : fond `bg` (alpha 0 = transparent sur la vidéo), puis tous les lots.
    pub fn present(&mut self, bg: Rgba) {
        let t0 = std::time::Instant::now();
        unsafe {
            glClearColor(bg[0], bg[1], bg[2], bg[3]);
            glClear(0x4000);
            glBindBuffer(0x8892, self.vbo);
            glBufferData(0x8892, (self.verts.len() * 4) as isize, self.verts.as_ptr() as _, 0x88E0);
            glActiveTexture(0x84C0);
            for &(m, t, st, n) in &self.calls {
                // 9 : découpe (zone rendue transparente, la vidéo du plan matériel apparaît dessous)
                glUniform1i(self.um, if m == 9 { 0 } else { m });
                if m != 0 && m != 9 {
                    glBindTexture(0x0DE1, t);
                }
                if m == 9 {
                    glBlendFunc(0, 0x0303);
                }
                glDrawArrays(4, st, n);
                if m == 9 {
                    glBlendFunc(1, 0x0303);
                }
            }
            eglSwapBuffers(self.dpy, self.surf);
        }
        self.t_present = t0.elapsed();
        self.verts.clear();
        self.calls.clear();
    }
}

/// Projection mémoire d'un fichier en lecture seule (gardée pour toute la vie du processus).
fn map(path: &str) -> Option<&'static [u8]> {
    use std::os::fd::AsRawFd;
    let f = std::fs::File::open(path).ok()?;
    let n = f.metadata().ok()?.len() as usize;
    let p = unsafe { libc::mmap(null_mut(), n, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0) };
    if p == libc::MAP_FAILED {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(p as *const u8, n) })
}
