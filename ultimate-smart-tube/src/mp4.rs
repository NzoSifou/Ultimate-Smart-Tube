use crate::buf::Src;
use crate::webm::Frame;
use std::collections::VecDeque;

#[inline]
fn u32be(d: &[u8]) -> u32 {
    u32::from_be_bytes([d[0], d[1], d[2], d[3]])
}
#[inline]
fn u64be(d: &[u8]) -> u64 {
    (u32be(d) as u64) << 32 | u32be(&d[4..]) as u64
}

struct Bx<'a>(&'a [u8]);
impl<'a> Iterator for Bx<'a> {
    type Item = (&'a [u8], &'a [u8]);
    fn next(&mut self) -> Option<Self::Item> {
        let d = self.0;
        if d.len() < 8 {
            return None;
        }
        let mut z = u32be(d) as usize;
        let mut h = 8;
        if z == 1 {
            if d.len() < 16 {
                return None;
            }
            z = u64be(&d[8..]) as usize;
            h = 16;
        } else if z == 0 {
            z = d.len();
        }
        if z < h || z > d.len() {
            return None;
        }
        self.0 = &d[z..];
        Some((&d[4..8], &d[h..z]))
    }
}

#[derive(Default)]
pub struct Mp4 {
    pub ts: u32,
    pub csd: Vec<Vec<u8>>,
    pub nal: u8,
    pub rate: i32,
    pub ch: i32,
    dbg: u8,
    /// index de recherche (temps µs, position du moof) d'après sidx ; fin de l'en-tête
    pub idx: Vec<(i64, u64)>,
    pub hdr_end: u64,
    pending: Option<(u64, u64, [u8; 4])>,
    pub mime: &'static str,
    pub w: i32,
    pub h: i32,
    dd: u32,
    ds: u32,
    df: u32,
    q: VecDeque<Frame>,
    skip_to: u64,
    in_mdat: bool,
}

/// Descripteurs MPEG-4 de esds : renvoie l'AudioSpecificConfig (tag 0x05) = csd-0 de l'AAC.
fn esds_asc(mut d: &[u8]) -> Option<Vec<u8>> {
    while d.len() >= 2 {
        let tag = d[0];
        let (mut len, mut i) = (0usize, 1);
        loop {
            let b = *d.get(i)?;
            len = len << 7 | (b & 0x7f) as usize;
            i += 1;
            if b & 0x80 == 0 || i > 4 {
                break;
            }
        }
        let body = d.get(i..i + len)?;
        match tag {
            0x05 => return Some(body.to_vec()),
            0x03 => {
                // ES_ID(2) + drapeaux(1) + champs optionnels, puis sous-descripteurs
                let fl = *body.get(2)?;
                let mut o = 3;
                if fl & 0x80 != 0 {
                    o += 2;
                }
                if fl & 0x40 != 0 {
                    o += 1 + *body.get(o)? as usize;
                }
                if fl & 0x20 != 0 {
                    o += 2;
                }
                return esds_asc(body.get(o..)?);
            }
            0x04 => return esds_asc(body.get(13..)?),
            _ => d = &d[i + len..],
        }
    }
    None
}

fn hdr(s: &mut Src) -> Option<(u64, u64, [u8; 4])> {
    let st = s.pos;
    let mut z = s.be(4)?;
    let mut t = [0u8; 4];
    s.fill(&mut t)?;
    if z == 1 {
        z = s.be(8)?;
    } else if z == 0 {
        z = u64::MAX / 2;
    }
    Some((st, z, t))
}

impl Mp4 {
    pub fn open(s: &mut Src) -> Option<Mp4> {
        let mut m = Mp4 { ts: 1000, ..Default::default() };
        loop {
            let (st, z, t) = hdr(s)?;
            let body = z - (s.pos - st);
            if &t == b"moov" {
                let v = s.vec(body as usize)?;
                m.walk(&v);
                // juste après moov : sidx (index) en VOD ; en direct, emsg/moof (gardé pour next())
                let h = hdr(s)?;
                if &h.2 == b"sidx" {
                    let b = s.vec((h.1 - (s.pos - h.0)) as usize)?;
                    m.sidx(&b, s.pos);
                } else {
                    m.pending = Some(h);
                }
                return Some(m);
            }
            s.skip(body)?;
        }
    }

    fn sidx(&mut self, b: &[u8], end: u64) {
        if b.len() < 24 {
            return;
        }
        let ts = u32be(&b[8..]).max(1) as i64;
        let (mut t, first, mut o) = if b[0] == 0 { (u32be(&b[12..]) as i64, u32be(&b[16..]) as u64, 20) } else { (u64be(&b[12..]) as i64, u64be(&b[20..]) as u64, 28) };
        let n = u16::from_be_bytes([b[o + 2], b[o + 3]]) as usize;
        o += 4;
        let mut off = end + first;
        self.hdr_end = off;
        for _ in 0..n {
            if o + 12 > b.len() {
                break;
            }
            self.idx.push((t * 1_000_000 / ts, off));
            off += (u32be(&b[o..]) & 0x7fff_ffff) as u64;
            t += u32be(&b[o + 4..]) as i64;
            o += 12;
        }
    }

    /// avcC -> csd-0 (SPS) et csd-1 (PPS) en Annex B ; mémorise la taille des préfixes de NAL.
    fn avcc(&mut self, c: &[u8]) {
        let Some(&b4) = c.get(4) else { return };
        self.nal = (b4 & 3) + 1;
        let mut o = 5;
        let mut out = Vec::new();
        for mask in [0x1f, 0xff] {
            let Some(&n) = c.get(o) else { return };
            o += 1;
            let mut ps = Vec::new();
            for _ in 0..(n & mask) {
                let Some(l) = c.get(o..o + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as usize) else { return };
                let Some(d) = c.get(o + 2..o + 2 + l) else { return };
                ps.extend_from_slice(&[0, 0, 0, 1]);
                ps.extend_from_slice(d);
                o += 2 + l;
            }
            out.push(ps);
        }
        self.csd = out;
    }

    /// H.264 : remplace en place les préfixes de longueur (4 octets) par des codes de début Annex B.
    pub fn annexb(&self, d: &mut [u8]) {
        if self.nal != 4 {
            return;
        }
        let mut i = 0;
        while i + 4 <= d.len() {
            let l = u32be(&d[i..]) as usize;
            d[i..i + 4].copy_from_slice(&[0, 0, 0, 1]);
            i += 4 + l;
        }
    }

    fn walk(&mut self, d: &[u8]) {
        for (t, p) in Bx(d) {
            match t {
                b"trak" | b"mdia" | b"minf" | b"stbl" | b"mvex" => self.walk(p),
                b"mdhd" => self.ts = if p[0] == 1 { u32be(&p[20..]) } else { u32be(&p[12..]) },
                b"trex" => {
                    self.dd = u32be(&p[12..]);
                    self.ds = u32be(&p[16..]);
                    self.df = u32be(&p[20..]);
                }
                b"stsd" => {
                    for (e, ep) in Bx(&p[8..]) {
                        if e == b"mp4a" && ep.len() >= 28 {
                            // AudioSampleEntry : canaux @16, fréquence 16.16 @24, puis boîtes filles (esds)
                            self.mime = "audio/mp4a-latm";
                            self.ch = u16::from_be_bytes([ep[16], ep[17]]) as i32;
                            self.rate = u16::from_be_bytes([ep[24], ep[25]]) as i32;
                            if let Some((_, es)) = Bx(&ep[28..]).find(|(t, _)| *t == b"esds") {
                                if let Some(asc) = esds_asc(es.get(4..).unwrap_or(&[])) {
                                    self.csd = vec![asc];
                                }
                            }
                            continue;
                        }
                        if ep.len() < 78 {
                            continue;
                        }
                        self.w = u16::from_be_bytes([ep[24], ep[25]]) as i32;
                        self.h = u16::from_be_bytes([ep[26], ep[27]]) as i32;
                        let (mime, ck): (&'static str, &[u8]) = match e {
                            b"av01" => ("video/av01", b"av1C"),
                            b"vp09" => ("video/x-vnd.on2.vp9", b"vpcC"),
                            b"avc1" => ("video/avc", b"avcC"),
                            _ => continue,
                        };
                        self.mime = mime;
                        if let Some((_, c)) = Bx(&ep[78..]).find(|(t, _)| *t == ck) {
                            if e == b"av01" {
                                self.csd = vec![c.to_vec()];
                            } else if e == b"avc1" {
                                self.avcc(c);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn moof(&mut self, st: u64, d: &[u8]) {
        for (t, p) in Bx(d) {
            if t != b"traf" {
                continue;
            }
            let (mut dd, mut ds, mut df, mut bt) = (self.dd, self.ds, self.df, 0u64);
            for (t2, p2) in Bx(p) {
                match t2 {
                    b"tfhd" => {
                        let fl = u32be(p2) & 0xFFFFFF;
                        let mut o = 8;
                        if fl & 1 != 0 {
                            o += 8
                        }
                        if fl & 2 != 0 {
                            o += 4
                        }
                        if fl & 8 != 0 {
                            dd = u32be(&p2[o..]);
                            o += 4
                        }
                        if fl & 0x10 != 0 {
                            ds = u32be(&p2[o..]);
                            o += 4
                        }
                        if fl & 0x20 != 0 {
                            df = u32be(&p2[o..]);
                        }
                    }
                    b"tfdt" => bt = if p2[0] == 1 { u64be(&p2[4..]) } else { u32be(&p2[4..]) as u64 },
                    b"trun" => {
                        let fl = u32be(p2) & 0xFFFFFF;
                        let n = u32be(&p2[4..]);
                        let mut o = 8;
                        if fl & 1 != 0 {
                            self.skip_to = (st as i64 + u32be(&p2[o..]) as i32 as i64) as u64;
                            o += 4;
                        }
                        let mut ff = None;
                        if fl & 4 != 0 {
                            ff = Some(u32be(&p2[o..]));
                            o += 4;
                        }
                        let ts = self.ts as i64;
                        for k in 0..n {
                            let mut rd = |on: bool, def: u32| {
                                if on {
                                    let v = u32be(&p2[o..]);
                                    o += 4;
                                    v
                                } else {
                                    def
                                }
                            };
                            let du = rd(fl & 0x100 != 0, dd);
                            let sz = rd(fl & 0x200 != 0, ds);
                            let mut sf = rd(fl & 0x400 != 0, df);
                            let cto = rd(fl & 0x800 != 0, 0) as i32 as i64;
                            if k == 0 {
                                if let Some(f) = ff {
                                    sf = f
                                }
                            }
                            self.q.push_back(Frame { size: sz as usize, pts: (bt as i64 + cto) * 1_000_000 / ts, key: sf & 0x10000 == 0 });
                            bt += du as u64;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn next(&mut self, s: &mut Src) -> Option<Frame> {
        loop {
            // les échantillons ne sont servis qu'une fois l'en-tête mdat consommé
            if self.in_mdat {
                if let Some(f) = self.q.pop_front() {
                    if self.dbg < 3 {
                        self.dbg += 1;
                        crate::l!("mp4 {} : trame {} o pts {} µs clé {} (ts {})", self.mime, f.size, f.pts, f.key, self.ts);
                    }
                    return Some(f);
                }
                self.in_mdat = false;
            }
            let (st, z, t) = match self.pending.take() {
                Some(h) => h,
                None => hdr(s)?,
            };
            let body = z - (s.pos - st);
            match &t {
                b"moof" => {
                    let v = s.vec(body as usize)?;
                    self.q.clear();
                    self.moof(st, &v);
                }
                // direct : chaque segment répète ftyp/moov/emsg (ignorés, codec inchangé)
                b"mdat" => {
                    if self.skip_to > s.pos {
                        s.skip(self.skip_to - s.pos)?;
                    }
                    self.in_mdat = true;
                }
                _ => s.skip(body)?,
            }
        }
    }
}
