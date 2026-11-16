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
    fn glDrawArrays(m: c_uint, f: c_int, n: c_int);
}

const VS: &str = "#version 300 es
layout(location=0) in vec2 p; layout(location=1) in vec2 t; layout(location=2) in vec4 c;
uniform vec2 s; out vec2 vt; out vec4 vc;
void main(){ gl_Position=vec4(p.x*2.0/s.x-1.0,1.0-p.y*2.0/s.y,0.0,1.0); vt=t; vc=c; }";
const FS: &str = "#version 300 es
precision mediump float; uniform sampler2D x; uniform int m; in vec2 vt; in vec4 vc; out vec4 o;
void main(){ if(m==0) o=vc; else if(m==1) o=vec4(texture(x,vt).rgb,1.0)*vc.a; else o=vc*texture(x,vt).r; }";

pub type Rgba = [f32; 4];

struct Glyph {
    uv: [f32; 4],
    w: f32,
    h: f32,
    xmin: f32,
    ymin: f32,
    adv: f32,
}

pub struct Gl {
    dpy: P,
    cfg: P,
    ctx: P,
    surf: P,
    pub w: f32,
    pub h: f32,
    prog: c_uint,
    um: c_int,
    us: c_int,
    vbo: c_uint,
    verts: Vec<f32>,
    calls: Vec<(i32, c_uint, i32, i32)>,
    fonts: [FontRef<'static>; 2],
    atlas: c_uint,
    ax: i32,
    ay: i32,
    arow: i32,
    glyphs: HashMap<(char, u16, u8), Glyph>,
}

const AT: i32 = 1024;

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
            for (i, (n, off)) in [(2, 0), (2, 8), (4, 16)].iter().enumerate() {
                glVertexAttribPointer(i as c_uint, *n, 0x1406, 0, 32, *off as *const c_void);
                glEnableVertexAttribArray(i as c_uint);
            }
            glEnable(0x0BE2);
            glBlendFunc(1, 0x0303); // alpha prémultiplié
            glPixelStorei(0x0CF5, 1);
            // police lue telle quelle (aucune analyse préalable) ; mémoire gardée pour toute la vie du processus
            let font = |p: &str| FontRef::try_from_slice(Box::leak(std::fs::read(p).unwrap_or_default().into_boxed_slice())).ok();
            let (Some(f0), Some(f1)) = (font("/system/fonts/Roboto-Regular.ttf"), font("/system/fonts/Roboto-Medium.ttf")) else {
                crate::l!("polices Roboto introuvables");
                return None;
            };
            let mut atlas = 0;
            glGenTextures(1, &mut atlas);
            glBindTexture(0x0DE1, atlas);
            for (p, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
                glTexParameteri(0x0DE1, p, v);
            }
            glTexImage2D(0x0DE1, 0, 0x8229, AT, AT, 0, 0x1903, 0x1401, null_mut());
            let mut g = Gl {
                dpy,
                cfg,
                ctx,
                surf,
                w: 0.0,
                h: 0.0,
                prog,
                um,
                us,
                vbo,
                verts: Vec::with_capacity(1 << 16),
                calls: Vec::new(),
                fonts: [f0, f1],
                atlas,
                ax: 1,
                ay: 1,
                arow: 0,
                glyphs: HashMap::new(),
            };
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

    pub fn tex_free(&self, t: c_uint) {
        unsafe { glDeleteTextures(1, &t) };
    }

    fn quad(&mut self, mode: i32, tex: c_uint, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], c: Rgba) {
        let st = self.verts.len() as i32 / 8;
        let (x1, y1) = (x + w, y + h);
        for (px, py, u, v) in [(x, y, uv[0], uv[1]), (x1, y, uv[2], uv[1]), (x, y1, uv[0], uv[3]), (x1, y, uv[2], uv[1]), (x1, y1, uv[2], uv[3]), (x, y1, uv[0], uv[3])] {
            self.verts.extend_from_slice(&[px, py, u, v, c[0], c[1], c[2], c[3]]);
        }
        match self.calls.last_mut() {
            Some(l) if l.0 == mode && l.1 == tex => l.3 += 6,
            _ => self.calls.push((mode, tex, st, 6)),
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        self.quad(0, 0, x, y, w, h, [0.0; 4], c);
    }

    pub fn image(&mut self, t: c_uint, x: f32, y: f32, w: f32, h: f32, a: f32) {
        self.quad(1, t, x, y, w, h, [0.0, 0.0, 1.0, 1.0], [a, a, a, a]);
    }

    fn glyph(&mut self, ch: char, px: u16, f: u8) -> Option<&Glyph> {
        let k = (ch, px, f);
        if !self.glyphs.contains_key(&k) {
            let font = &self.fonts[f as usize];
            let id = font.glyph_id(ch);
            if id.0 == 0 && !ch.is_whitespace() {
                return None;
            }
            // taille en pixels par em (comme une taille de police CSS)
            let sc = PxScale::from(px as f32 * font.height_unscaled() / font.units_per_em().unwrap_or(2048.0));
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
            };
            self.ax += gw + 1;
            self.arow = self.arow.max(gh);
            self.glyphs.insert(k, g);
        }
        self.glyphs.get(&k)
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
            let (adv, gw, gh, gx, gy, uv) = (g.adv, g.w, g.h, g.xmin, g.ymin, g.uv);
            if full > max_w && cx + adv > x + max_w - ell {
                let Some(e) = self.glyph('…', px, f) else { break };
                let (ew, eh, ex, ey, euv) = (e.w, e.h, e.xmin, e.ymin, e.uv);
                let a = self.atlas;
                self.quad(2, a, (cx + ex).round(), (by + ey).round(), ew, eh, euv, c);
                return cx + ell - x;
            }
            if gw > 0.0 {
                let a = self.atlas;
                self.quad(2, a, (cx + gx).round(), (by + gy).round(), gw, gh, uv, c);
            }
            cx += adv;
        }
        cx - x
    }

    /// Texte sur au plus `lines` lignes (coupure aux espaces), la dernière tronquée.
    pub fn text_wrap(&mut self, s: &str, x: f32, by: f32, lh: f32, px: u16, f: u8, c: Rgba, max_w: f32, lines: usize) {
        let words: Vec<&str> = s.split(' ').collect();
        let (mut i, mut ln) = (0, 0);
        while i < words.len() && ln < lines {
            if ln == lines - 1 {
                self.text(&words[i..].join(" "), x, by + lh * ln as f32, px, f, c, max_w);
                return;
            }
            let mut line = String::from(words[i]);
            let mut j = i + 1;
            while j < words.len() {
                let t = format!("{line} {}", words[j]);
                if self.measure(&t, px, f) > max_w {
                    break;
                }
                line = t;
                j += 1;
            }
            self.text(&line, x, by + lh * ln as f32, px, f, c, max_w);
            i = j;
            ln += 1;
        }
    }

    /// Envoie la trame : fond `bg` (alpha 0 = transparent sur la vidéo), puis tous les lots.
    pub fn present(&mut self, bg: Rgba) {
        unsafe {
            glClearColor(bg[0], bg[1], bg[2], bg[3]);
            glClear(0x4000);
            glBindBuffer(0x8892, self.vbo);
            glBufferData(0x8892, (self.verts.len() * 4) as isize, self.verts.as_ptr() as _, 0x88E0);
            glActiveTexture(0x84C0);
            for &(m, t, st, n) in &self.calls {
                glUniform1i(self.um, m);
                if m != 0 {
                    glBindTexture(0x0DE1, t);
                }
                glDrawArrays(4, st, n);
            }
            eglSwapBuffers(self.dpy, self.surf);
        }
        self.verts.clear();
        self.calls.clear();
    }
}
