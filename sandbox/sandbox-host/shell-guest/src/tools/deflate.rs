//! DEFLATE (RFC 1951) inflate and a fixed-Huffman LZ77 deflate, with the gzip (RFC 1952)
//! and zlib (RFC 1950) wrappers and their checksums. Used by `gzip`, `zip`, `tar -z` and
//! `git` objects (G2, G3). Written for this crate (SG-AS-2).

pub fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *e = c;
        }
        t
    });
    let mut c = !0u32;
    for &b in data {
        c = t[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

// ---- inflate ---------------------------------------------------------------------------

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
    bit: u32,
    nbits: u32,
}

impl Bits<'_> {
    fn need(&mut self, n: u32) -> Result<(), String> {
        while self.nbits < n {
            let b = *self
                .d
                .get(self.pos)
                .ok_or("unexpected end of compressed data")?;
            self.pos += 1;
            self.bit |= (b as u32) << self.nbits;
            self.nbits += 8;
        }
        Ok(())
    }
    fn get(&mut self, n: u32) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.nbits -= n;
        Ok(v)
    }
    fn align(&mut self) {
        self.bit = 0;
        self.nbits = 0;
    }
}

struct Huff {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huff {
    fn new(lengths: &[u8]) -> Result<Huff, String> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huff { counts, symbols })
    }
    fn decode(&self, b: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.get(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("invalid Huffman code".into())
    }
}

const LBASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEXT: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DEXT: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn fixed_tables() -> (Huff, Huff) {
    let mut l = [0u8; 288];
    for (i, x) in l.iter_mut().enumerate() {
        *x = match i {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    (Huff::new(&l).unwrap(), Huff::new(&[5u8; 30]).unwrap())
}

/// Inflates a raw DEFLATE stream; returns the data and the bytes consumed.
pub fn inflate(d: &[u8], limit: usize) -> Result<(Vec<u8>, usize), String> {
    let mut b = Bits {
        d,
        pos: 0,
        bit: 0,
        nbits: 0,
    };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = b.get(1)?;
        let kind = b.get(2)?;
        match kind {
            0 => {
                b.align();
                if b.pos + 4 > d.len() {
                    return Err("unexpected end of compressed data".into());
                }
                let len = u16::from_le_bytes([d[b.pos], d[b.pos + 1]]) as usize;
                let nlen = u16::from_le_bytes([d[b.pos + 2], d[b.pos + 3]]) as usize;
                if len != (!nlen & 0xffff) {
                    return Err("invalid stored block".into());
                }
                b.pos += 4;
                let end = b.pos + len;
                out.extend_from_slice(
                    d.get(b.pos..end)
                        .ok_or("unexpected end of compressed data")?,
                );
                b.pos = end;
            }
            1 | 2 => {
                let (lit, dist) = if kind == 1 {
                    fixed_tables()
                } else {
                    let hlit = b.get(5)? as usize + 257;
                    let hdist = b.get(5)? as usize + 1;
                    let hclen = b.get(4)? as usize + 4;
                    const ORD: [usize; 19] = [
                        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                    ];
                    let mut cl = [0u8; 19];
                    for &o in ORD.iter().take(hclen) {
                        cl[o] = b.get(3)? as u8;
                    }
                    let ch = Huff::new(&cl)?;
                    let mut lens = vec![0u8; hlit + hdist];
                    let mut i = 0;
                    while i < hlit + hdist {
                        let sym = ch.decode(&mut b)?;
                        match sym {
                            0..=15 => {
                                lens[i] = sym as u8;
                                i += 1;
                            }
                            16 => {
                                if i == 0 {
                                    return Err("invalid repeat".into());
                                }
                                let prev = lens[i - 1];
                                for _ in 0..3 + b.get(2)? {
                                    *lens.get_mut(i).ok_or("invalid repeat")? = prev;
                                    i += 1;
                                }
                            }
                            17 => i += 3 + b.get(3)? as usize,
                            _ => i += 11 + b.get(7)? as usize,
                        }
                    }
                    if i > hlit + hdist {
                        return Err("invalid code lengths".into());
                    }
                    (Huff::new(&lens[..hlit])?, Huff::new(&lens[hlit..])?)
                };
                loop {
                    let sym = lit.decode(&mut b)?;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let si = (sym - 257) as usize;
                        if si >= 29 {
                            return Err("invalid length code".into());
                        }
                        let len = LBASE[si] as usize + b.get(LEXT[si] as u32)? as usize;
                        let ds = dist.decode(&mut b)? as usize;
                        if ds >= 30 {
                            return Err("invalid distance code".into());
                        }
                        let dd = DBASE[ds] as usize + b.get(DEXT[ds] as u32)? as usize;
                        if dd > out.len() {
                            return Err("invalid distance".into());
                        }
                        let start = out.len() - dd;
                        for k in 0..len {
                            let x = out[start + k];
                            out.push(x);
                        }
                    }
                    if out.len() > limit {
                        return Err("decompressed data too large".into());
                    }
                }
            }
            _ => return Err("invalid block type".into()),
        }
        if out.len() > limit {
            return Err("decompressed data too large".into());
        }
        if last == 1 {
            break;
        }
    }
    Ok((out, b.pos))
}

// ---- deflate (fixed Huffman, LZ77 with hash chains) ------------------------------------

struct Out {
    v: Vec<u8>,
    bit: u32,
    n: u32,
}

impl Out {
    fn put(&mut self, val: u32, n: u32) {
        self.bit |= val << self.n;
        self.n += n;
        while self.n >= 8 {
            self.v.push(self.bit as u8);
            self.bit >>= 8;
            self.n -= 8;
        }
    }
    /// Huffman codes are written most significant bit first.
    fn code(&mut self, code: u32, len: u32) {
        let mut r = 0;
        for i in 0..len {
            r |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.put(r, len);
    }
    fn lit(&mut self, s: u32) {
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xC0 + s - 280, 8),
        }
    }
}

/// Compresses `data` as one fixed-Huffman block. `level` 0 stores without compression.
pub fn deflate(data: &[u8], level: u32) -> Vec<u8> {
    let mut o = Out {
        v: Vec::new(),
        bit: 0,
        n: 0,
    };
    if level == 0 {
        if data.is_empty() {
            return vec![1, 0, 0, 0xff, 0xff];
        }
        let chunks: Vec<&[u8]> = data.chunks(65535).collect();
        for (i, c) in chunks.iter().enumerate() {
            o.v.push(if i + 1 == chunks.len() { 1 } else { 0 });
            o.v.extend_from_slice(&(c.len() as u16).to_le_bytes());
            o.v.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
            o.v.extend_from_slice(c);
        }
        return o.v;
    }
    o.put(1, 1);
    o.put(1, 2);
    const WIN: usize = 32768;
    const HBITS: usize = 15;
    let chain = match level {
        1..=3 => 8,
        4..=6 => 32,
        _ => 128,
    };
    let mut head = vec![usize::MAX; 1 << HBITS];
    let mut prev = vec![usize::MAX; data.len().max(1)];
    let hash = |i: usize| -> usize {
        let v = (data[i] as u32) << 16 | (data[i + 1] as u32) << 8 | data[i + 2] as u32;
        (v.wrapping_mul(2_654_435_761) >> (32 - HBITS)) as usize
    };
    let mut i = 0;
    while i < data.len() {
        let mut best_len = 0;
        let mut best_dist = 0;
        if i + 2 < data.len() {
            let h = hash(i);
            let mut cand = head[h];
            let mut tries = 0;
            while cand != usize::MAX && i - cand <= WIN && tries < chain {
                let max = (data.len() - i).min(258);
                let mut l = 0;
                while l < max && data[cand + l] == data[i + l] {
                    l += 1;
                }
                if l > best_len {
                    best_len = l;
                    best_dist = i - cand;
                    if l == max {
                        break;
                    }
                }
                cand = prev[cand];
                tries += 1;
            }
            prev[i] = head[h];
            head[h] = i;
        }
        if best_len >= 3 {
            let li = LBASE.iter().rposition(|&b| b as usize <= best_len).unwrap();
            o.lit(257 + li as u32);
            o.put((best_len - LBASE[li] as usize) as u32, LEXT[li] as u32);
            let di = DBASE
                .iter()
                .rposition(|&b| b as usize <= best_dist)
                .unwrap();
            o.code(di as u32, 5);
            o.put((best_dist - DBASE[di] as usize) as u32, DEXT[di] as u32);
            for k in 1..best_len {
                let p = i + k;
                if p + 2 < data.len() {
                    let h = hash(p);
                    prev[p] = head[h];
                    head[h] = p;
                }
            }
            i += best_len;
        } else {
            o.lit(data[i] as u32);
            i += 1;
        }
    }
    o.lit(256);
    if o.n > 0 {
        o.v.push(o.bit as u8);
    }
    o.v
}

// ---- wrappers --------------------------------------------------------------------------

pub fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut v = vec![0x78, 0x01];
    v.extend(deflate(data, 6));
    v.extend_from_slice(&adler32(data).to_be_bytes());
    v
}

/// Inflates a zlib stream; returns the data and the bytes consumed.
pub fn zlib_decompress(d: &[u8], limit: usize) -> Result<(Vec<u8>, usize), String> {
    if d.len() < 2 || d[0] & 0x0f != 8 || !(((d[0] as u16) << 8) | d[1] as u16).is_multiple_of(31) {
        return Err("not a zlib stream".into());
    }
    let (out, used) = inflate(&d[2..], limit)?;
    Ok((out, 2 + used + 4))
}

pub fn gzip_compress(data: &[u8], level: u32) -> Vec<u8> {
    let mut v = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    v.extend(deflate(data, level));
    v.extend_from_slice(&crc32(data).to_le_bytes());
    v.extend_from_slice(&(data.len() as u32).to_le_bytes());
    v
}

/// Inflates every gzip member of `d`.
pub fn gzip_decompress(d: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut p = 0;
    while p < d.len() {
        let m = &d[p..];
        if m.len() < 18 || m[0] != 0x1f || m[1] != 0x8b || m[2] != 8 {
            if p > 0 && m.iter().all(|&b| b == 0) {
                break;
            }
            return Err("not in gzip format".into());
        }
        let flg = m[3];
        let mut i = 10;
        if flg & 4 != 0 {
            let xlen = u16::from_le_bytes([
                *m.get(i).ok_or("truncated")?,
                *m.get(i + 1).ok_or("truncated")?,
            ]) as usize;
            i += 2 + xlen;
        }
        for bit in [8u8, 16] {
            if flg & bit != 0 {
                while *m.get(i).ok_or("truncated")? != 0 {
                    i += 1;
                }
                i += 1;
            }
        }
        if flg & 2 != 0 {
            i += 2;
        }
        let (data, used) = inflate(
            m.get(i..).ok_or("truncated")?,
            limit.saturating_sub(out.len()),
        )?;
        let t = i + used;
        if m.len() < t + 8 {
            return Err("unexpected end of file".into());
        }
        let crc = u32::from_le_bytes([m[t], m[t + 1], m[t + 2], m[t + 3]]);
        if crc != crc32(&data) {
            return Err("invalid compressed data--crc error".into());
        }
        out.extend(data);
        p += t + 8;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let samples: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"a".to_vec(),
            b"hello hello hello hello world".to_vec(),
            (0..70000u32).map(|i| (i * 7 % 251) as u8).collect(),
            b"abc".repeat(20000),
        ];
        for s in samples {
            for lvl in [0, 1, 6, 9] {
                let c = deflate(&s, lvl);
                assert_eq!(inflate(&c, usize::MAX).unwrap().0, s);
            }
            assert_eq!(
                gzip_decompress(&gzip_compress(&s, 6), usize::MAX).unwrap(),
                s
            );
            assert_eq!(
                zlib_decompress(&zlib_compress(&s), usize::MAX).unwrap().0,
                s
            );
        }
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn inflates_a_dynamic_block() {
        // Raw DEFLATE with a dynamic-Huffman block (BTYPE 2), from zlib level 9.
        let raw: [u8; 92] = [
            0xed, 0x8e, 0xc1, 0x15, 0x40, 0x30, 0x10, 0x05, 0xef, 0xaa, 0xf8, 0x1a, 0x50, 0x8b,
            0x43, 0x1a, 0x48, 0x08, 0x16, 0xb1, 0x92, 0x08, 0x92, 0xea, 0xed, 0x51, 0x03, 0x6e,
            0xce, 0x33, 0xf3, 0xde, 0xa8, 0xc9, 0xc2, 0x27, 0xea, 0x16, 0x98, 0xc0, 0xd7, 0x86,
            0x81, 0x6f, 0xcc, 0xc9, 0xed, 0x11, 0x7c, 0xda, 0x80, 0x43, 0xf0, 0xaa, 0x4b, 0x46,
            0xcf, 0x63, 0x03, 0xf5, 0x99, 0xdc, 0x6a, 0xf1, 0x5c, 0x86, 0x11, 0xe9, 0xa2, 0x63,
            0xc2, 0x40, 0xa7, 0x15, 0x54, 0xec, 0x86, 0x95, 0x7c, 0xe2, 0x20, 0xed, 0x18, 0xeb,
            0x4a, 0xfd, 0xbf, 0xff, 0xef, 0xeb, 0xf7, 0x01,
        ];
        let line = [
            b"The quick brown fox jumps over the lazy dog. ".repeat(3),
            b"Pack my box with five dozen liquor jugs!\n".to_vec(),
        ]
        .concat();
        assert_eq!(inflate(&raw, 1 << 20).unwrap().0, line.repeat(4));
    }
}
