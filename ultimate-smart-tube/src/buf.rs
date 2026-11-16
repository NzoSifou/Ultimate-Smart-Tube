use crate::{GEN, STOP};
use std::collections::VecDeque;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const W: Duration = Duration::from_millis(100);

/// Tuyau d'octets téléchargeur -> démultiplexeur. Les octets lus sont libérés tout de suite.
pub struct Pipe {
    m: Mutex<(VecDeque<u8>, bool)>,
    cv: Condvar,
    /// génération de lecture : un saut dans la vidéo en ouvre une nouvelle, les anciens tuyaux s'arrêtent
    pub epoch: u64,
}

impl Pipe {
    pub fn new() -> Self {
        Self { m: Mutex::new((VecDeque::with_capacity(1 << 20), false)), cv: Condvar::new(), epoch: GEN.load(Relaxed) }
    }
    pub fn push(&self, d: &[u8]) {
        self.m.lock().unwrap().0.extend(d);
        self.cv.notify_all();
    }
    pub fn end(&self) {
        self.m.lock().unwrap().1 = true;
        self.cv.notify_all();
    }
    /// Arrêt de la lecture, ou tuyau périmé après un saut.
    #[inline]
    pub fn dead(&self) -> bool {
        STOP.load(Relaxed) || GEN.load(Relaxed) != self.epoch
    }
    pub fn len(&self) -> usize {
        self.m.lock().unwrap().0.len()
    }
    pub fn ended(&self) -> bool {
        self.m.lock().unwrap().1
    }
    pub fn wait_room(&self, max: usize) -> bool {
        let mut p = self.m.lock().unwrap();
        while p.0.len() > max {
            if self.dead() {
                return false;
            }
            p = self.cv.wait_timeout(p, W).unwrap().0;
        }
        !self.dead()
    }
    /// Lit entre 1 et d.len() octets (bloquant). 0 = fin/arrêt.
    fn some(&self, d: &mut [u8]) -> usize {
        let mut p = self.m.lock().unwrap();
        while p.0.is_empty() {
            if p.1 || self.dead() {
                return 0;
            }
            p = self.cv.wait_timeout(p, W).unwrap().0;
        }
        let k = d.len().min(p.0.len());
        let (a, b) = p.0.as_slices();
        let ka = k.min(a.len());
        d[..ka].copy_from_slice(&a[..ka]);
        if k > ka {
            d[ka..k].copy_from_slice(&b[..k - ka]);
        }
        p.0.drain(..k);
        drop(p);
        self.cv.notify_all();
        k
    }
}

const LB: usize = 64 << 10;

/// Lecteur séquentiel avec cache local : un seul verrou par bloc de 64 Ko au lieu d'un par octet.
pub struct Src {
    pub p: Arc<Pipe>,
    pub pos: u64,
    b: Box<[u8]>,
    bp: usize,
    bl: usize,
}

impl Src {
    pub fn new(p: Arc<Pipe>) -> Self {
        Self { p, pos: 0, b: vec![0; LB].into_boxed_slice(), bp: 0, bl: 0 }
    }
    #[inline]
    fn refill(&mut self) -> Option<()> {
        self.bl = self.p.some(&mut self.b);
        self.bp = 0;
        if self.bl == 0 { None } else { Some(()) }
    }
    #[inline]
    pub fn u8(&mut self) -> Option<u8> {
        if self.bp == self.bl {
            self.refill()?;
        }
        let v = self.b[self.bp];
        self.bp += 1;
        self.pos += 1;
        Some(v)
    }
    pub fn fill(&mut self, d: &mut [u8]) -> Option<()> {
        let mut o = 0;
        while o < d.len() {
            if self.bp < self.bl {
                let k = (d.len() - o).min(self.bl - self.bp);
                d[o..o + k].copy_from_slice(&self.b[self.bp..self.bp + k]);
                self.bp += k;
                o += k;
            } else if d.len() - o >= LB {
                // gros morceau : copie directe du tuyau vers la destination (tampon du décodeur)
                let k = self.p.some(&mut d[o..]);
                if k == 0 {
                    return None;
                }
                o += k;
            } else {
                self.refill()?;
            }
        }
        self.pos += d.len() as u64;
        Some(())
    }
    pub fn vec(&mut self, n: usize) -> Option<Vec<u8>> {
        let mut v = vec![0; n];
        self.fill(&mut v)?;
        Some(v)
    }
    pub fn skip(&mut self, mut n: u64) -> Option<()> {
        self.pos += n;
        while n > 0 {
            if self.bp == self.bl {
                self.refill()?;
            }
            let k = (n as usize).min(self.bl - self.bp);
            self.bp += k;
            n -= k as u64;
        }
        Some(())
    }
    pub fn be(&mut self, n: usize) -> Option<u64> {
        let mut v = 0u64;
        for _ in 0..n {
            v = v << 8 | self.u8()? as u64;
        }
        Some(v)
    }
}
