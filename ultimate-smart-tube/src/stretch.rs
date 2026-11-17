//! Changement de vitesse sans changer la hauteur du son (WSOLA) : trames de 20 ms fenêtrées (Hann),
//! recouvrement de moitié, chaque trame est cherchée à ±5 ms de sa place nominale pour prolonger au mieux
//! la précédente (corrélation sur un échantillon sur deux). PCM 16 bits entrelacé.
pub struct Stretch {
    ch: usize,
    hs: usize,
    d: usize,
    speed: f64,
    win: Vec<f32>,
    /// entrée (entrelacée) à partir de l'échantillon absolu `base`
    inb: Vec<f32>,
    base: usize,
    nom: f64,
    prev: usize,
    first: bool,
    tail: Vec<f32>,
    /// sortie produite, et repères (trame de sortie, position d'entrée nominale) pour l'horloge
    pub out: Vec<i16>,
    pub marks: Vec<(usize, f64)>,
}

impl Stretch {
    pub fn new(ch: usize, rate: usize, speed: f64) -> Stretch {
        let hs = (rate / 100).max(64); // 10 ms
        let n = 2 * hs;
        let win = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
        Stretch { ch, hs, d: rate / 200, speed, win, inb: Vec::new(), base: 0, nom: 0.0, prev: 0, first: true, tail: vec![0.0; hs * ch], out: Vec::new(), marks: Vec::new() }
    }

    #[inline]
    fn mono(&self, i: usize) -> f32 {
        let o = (i - self.base) * self.ch;
        if self.ch == 1 { self.inb[o] } else { self.inb[o] + self.inb[o + 1] }
    }

    pub fn push(&mut self, pcm: &[i16]) {
        self.inb.extend(pcm.iter().map(|&x| x as f32));
        let (ch, hs, d) = (self.ch, self.hs, self.d);
        loop {
            let end = self.base + self.inb.len() / ch;
            let nom = self.nom.round() as usize;
            let (lo, hi) = if self.first { (nom, nom) } else { (nom.saturating_sub(d).max(self.base), nom + d) };
            let tpl = self.prev + hs;
            if hi + 2 * hs > end || (!self.first && tpl + hs > end) || lo < self.base {
                break;
            }
            // position qui prolonge le mieux la trame précédente
            let mut p = lo;
            if !self.first {
                let mut best = f32::MIN;
                let mut q = lo;
                while q <= hi {
                    let (mut c, mut e) = (0.0f32, 1e-3f32);
                    let mut j = 0;
                    while j < hs {
                        let x = self.mono(q + j);
                        c += x * self.mono(tpl + j);
                        e += x * x;
                        j += 2;
                    }
                    let s = c / e.sqrt();
                    if s > best {
                        best = s;
                        p = q;
                    }
                    q += 2;
                }
            }
            // addition avec recouvrement
            self.marks.push((self.out.len() / ch, self.nom));
            for j in 0..hs {
                let o = (p + j - self.base) * ch;
                for c in 0..ch {
                    let v = self.tail[j * ch + c] + self.win[j] * self.inb[o + c];
                    self.out.push(v.clamp(-32768.0, 32767.0) as i16);
                }
            }
            for j in 0..hs {
                let o = (p + hs + j - self.base) * ch;
                for c in 0..ch {
                    self.tail[j * ch + c] = self.win[hs + j] * self.inb[o + c];
                }
            }
            self.prev = p;
            self.first = false;
            self.nom += hs as f64 * self.speed;
            // on oublie l'entrée qui ne servira plus
            let keep = (self.prev + hs).min((self.nom as usize).saturating_sub(d));
            if keep > self.base {
                self.inb.drain(..(keep - self.base) * ch);
                self.base = keep;
            }
        }
    }
}
