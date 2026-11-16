use crate::buf::Src;

#[derive(Default, Debug)]
pub struct Track {
    pub num: u64,
    pub codec: String,
    pub private: Vec<u8>,
    pub w: i32,
    pub h: i32,
    pub ch: i32,
    pub rate: i32,
    pub delay: u64,
    pub preroll: u64,
}

pub struct Frame {
    pub size: usize,
    pub pts: i64,
    pub key: bool,
}

pub struct Webm {
    pub tracks: Vec<Track>,
    pub want: u64,
    scale: i64,
    ctc: i64,
    /// index de recherche : (temps µs, position du Cluster) d'après les Cues ; fin de l'en-tête
    pub idx: Vec<(i64, u64)>,
    pub hdr_end: u64,
}

fn id(s: &mut Src) -> Option<u32> {
    let b = s.u8()?;
    let l = b.leading_zeros() as usize + 1;
    if l > 4 {
        return None;
    }
    let mut v = b as u32;
    for _ in 1..l {
        v = v << 8 | s.u8()? as u32;
    }
    Some(v)
}

pub fn sz(s: &mut Src) -> Option<u64> {
    let b = s.u8()?;
    let l = b.leading_zeros() as usize + 1;
    if l > 8 {
        return None;
    }
    let m = 0xFFu64 >> l;
    let mut v = b as u64 & m;
    let mut all = v == m;
    for _ in 1..l {
        let c = s.u8()?;
        all &= c == 0xFF;
        v = v << 8 | c as u64;
    }
    Some(if all { u64::MAX } else { v })
}

fn flt(s: &mut Src, n: u64) -> Option<f64> {
    Some(if n == 4 { f32::from_bits(s.be(4)? as u32) as f64 } else { f64::from_bits(s.be(8)?) })
}

fn track(s: &mut Src, n: u64) -> Option<Track> {
    let end = s.pos + n;
    let mut t = Track::default();
    while s.pos < end {
        let i = id(s)?;
        let n = sz(s)?;
        match i {
            0xD7 => t.num = s.be(n as usize)?,
            0x86 => t.codec = String::from_utf8_lossy(&s.vec(n as usize)?).into_owned(),
            0x63A2 => t.private = s.vec(n as usize)?,
            0x56AA => t.delay = s.be(n as usize)?,
            0x56BB => t.preroll = s.be(n as usize)?,
            0xE0 | 0xE1 => {} // Video / Audio : on descend
            0xB0 => t.w = s.be(n as usize)? as i32,
            0xBA => t.h = s.be(n as usize)? as i32,
            0xB5 => t.rate = flt(s, n)? as i32,
            0x9F => t.ch = s.be(n as usize)? as i32,
            _ => s.skip(n)?,
        }
    }
    Some(t)
}

impl Webm {
    pub fn open(s: &mut Src) -> Option<Webm> {
        let mut w = Webm { tracks: vec![], want: 0, scale: 1_000_000, ctc: 0, idx: vec![], hdr_end: 0 };
        let mut seg0 = 0u64;
        let mut cues: Vec<(i64, u64)> = Vec::new();
        loop {
            let st = s.pos;
            let i = id(s)?;
            let n = sz(s)?;
            match i {
                0x18538067 => seg0 = s.pos,
                0x1C53BB6B => {
                    // Cues : CuePoint{ CueTime, CueTrackPositions{ CueClusterPosition (relative au Segment) } }
                    let end = s.pos + n;
                    while s.pos < end {
                        let (ci, cn) = (id(s)?, sz(s)?);
                        if ci != 0xBB {
                            s.skip(cn)?;
                            continue;
                        }
                        let pend = s.pos + cn;
                        let (mut t, mut pos) = (0i64, None);
                        while s.pos < pend {
                            let (ei, en) = (id(s)?, sz(s)?);
                            match ei {
                                0xB3 => t = s.be(en as usize)? as i64,
                                0xB7 => {
                                    let tend = s.pos + en;
                                    while s.pos < tend {
                                        let (ki, kn) = (id(s)?, sz(s)?);
                                        if ki == 0xF1 && pos.is_none() {
                                            pos = Some(s.be(kn as usize)?);
                                        } else {
                                            s.skip(kn)?;
                                        }
                                    }
                                }
                                _ => s.skip(en)?,
                            }
                        }
                        if let Some(p) = pos {
                            cues.push((t, seg0 + p));
                        }
                    }
                }
                0x1549A966 => {
                    let end = s.pos + n;
                    while s.pos < end {
                        let ci = id(s)?;
                        let cn = sz(s)?;
                        if ci == 0x2AD7B1 {
                            w.scale = s.be(cn as usize)? as i64;
                        } else {
                            s.skip(cn)?;
                        }
                    }
                }
                0x1654AE6B => {
                    let end = s.pos + n;
                    while s.pos < end {
                        let ci = id(s)?;
                        let cn = sz(s)?;
                        if ci == 0xAE {
                            w.tracks.push(track(s, cn)?);
                        } else {
                            s.skip(cn)?;
                        }
                    }
                }
                0x1F43B675 => {
                    w.hdr_end = st;
                    w.idx = cues.iter().map(|&(t, p)| (t * w.scale / 1000, p)).collect();
                    return Some(w);
                }
                _ => s.skip(n)?,
            }
        }
    }

    pub fn next(&mut self, s: &mut Src) -> Option<Frame> {
        loop {
            let i = id(s)?;
            let n = sz(s)?;
            match i {
                0x1F43B675 | 0xA0 | 0x18538067 => {}
                0xE7 => self.ctc = s.be(n as usize)? as i64,
                0xA3 | 0xA1 => {
                    let p0 = s.pos;
                    let tn = sz(s)?;
                    let tc = s.be(2)? as u16 as i16 as i64;
                    let fl = s.u8()?;
                    let ps = n - (s.pos - p0);
                    if tn == self.want && fl & 0x06 == 0 {
                        return Some(Frame { size: ps as usize, pts: (self.ctc + tc) * self.scale / 1000, key: i == 0xA3 && fl & 0x80 != 0 });
                    }
                    s.skip(ps)?;
                }
                _ => s.skip(n)?,
            }
        }
    }
}
