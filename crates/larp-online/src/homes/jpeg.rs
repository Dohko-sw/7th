//! A baseline JPEG of a picture, for the photo of a home: the server takes nothing else and this
//! needs no library. Three colours at full size, the tables of the standard's annex K. And the way
//! back, for the photos our own menus show: what [`encode`] writes, and nothing else.

const LIGHT: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18,
    22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const COLOUR: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57,
    50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// How many codes there are of each length, and what they say. One pair serves the three colours.
const DC_COUNTS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_SAYS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const AC_COUNTS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7D];
const AC_SAYS: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91,
    0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17, 0x18, 0x19, 0x1A,
    0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53,
    0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79,
    0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5,
    0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9,
    0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2,
    0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
];

struct Bits {
    out: Vec<u8>,
    held: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, code: u16, long: u8) {
        for i in (0..long).rev() {
            self.held = self.held << 1 | u32::from(code >> i & 1);
            self.n += 1;
            if self.n == 8 {
                self.out.push(self.held as u8);
                if self.held as u8 == 0xFF {
                    self.out.push(0);
                }
                (self.held, self.n) = (0, 0);
            }
        }
    }

    /// Its size's code, then the number itself.
    fn number(&mut self, codes: &[(u16, u8); 256], run: u8, v: i32) {
        let size = 32 - v.unsigned_abs().leading_zeros() as u8;
        let (code, long) = codes[usize::from(run << 4 | size)];
        self.put(code, long);
        self.put((if v < 0 { v - 1 } else { v }) as u16 & ((1u32 << size) - 1) as u16, size);
    }
}

fn codes(counts: &[u8; 16], says: &[u8]) -> [(u16, u8); 256] {
    let (mut all, mut code, mut at) = ([(0, 0); 256], 0u16, 0);
    for (i, n) in counts.iter().enumerate() {
        for _ in 0..*n {
            all[usize::from(says[at])] = (code, i as u8 + 1);
            (code, at) = (code + 1, at + 1);
        }
        code <<= 1;
    }
    all
}

fn part(out: &mut Vec<u8>, mark: u8, body: &[&[u8]]) {
    let long = 2 + body.iter().map(|b| b.len()).sum::<usize>();
    out.extend([0xFF, mark, (long >> 8) as u8, long as u8]);
    body.iter().for_each(|b| out.extend(*b));
}

/// `rgb`: rows from the top, three bytes a pixel. `quality`: 1 to 100.
pub fn encode(rgb: &[u8], w: usize, h: usize, quality: u32) -> Option<Vec<u8>> {
    if w == 0 || h == 0 || w > 4_096 || h > 4_096 || rgb.len() != w * h * 3 {
        return None;
    }
    let q = quality.clamp(1, 100);
    let scale = if q < 50 { 5_000 / q } else { 200 - 2 * q };
    let table = |t: &[u8; 64]| t.map(|v| ((u32::from(v) * scale + 50) / 100).clamp(1, 255) as u8);
    let tables = [table(&LIGHT), table(&COLOUR)];
    let (dc, ac) = (codes(&DC_COUNTS, &DC_SAYS), codes(&AC_COUNTS, &AC_SAYS));

    let mut out = vec![0xFF, 0xD8];
    part(&mut out, 0xE0, &[b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"]);
    for (i, t) in tables.iter().enumerate() {
        part(&mut out, 0xDB, &[&[i as u8], &ZIGZAG.map(|z| t[z])]);
    }
    let size = [8, (h >> 8) as u8, h as u8, (w >> 8) as u8, w as u8, 3];
    part(&mut out, 0xC0, &[&size, &[1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]]);
    part(&mut out, 0xC4, &[&[0], &DC_COUNTS, &DC_SAYS]);
    part(&mut out, 0xC4, &[&[0x10], &AC_COUNTS, &AC_SAYS]);
    part(&mut out, 0xDA, &[&[3, 1, 0, 2, 0, 3, 0, 0, 63, 0]]);

    // Row u: the u-th wave at the eight points.
    let waves: [[f32; 8]; 8] = std::array::from_fn(|u| {
        std::array::from_fn(|x| {
            let k = if u == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
            0.5 * k * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos()
        })
    });
    let mut bits = Bits { out, held: 0, n: 0 };
    let mut last = [0i32; 3];
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            // Past the edge, the last pixel again.
            let mut blocks = [[0f32; 64]; 3];
            for i in 0..64 {
                let at = ((by + i / 8).min(h - 1) * w + (bx + i % 8).min(w - 1)) * 3;
                let [r, g, b] = [rgb[at], rgb[at + 1], rgb[at + 2]].map(f32::from);
                blocks[0][i] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                blocks[1][i] = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
                blocks[2][i] = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
            }
            for (c, block) in blocks.iter().enumerate() {
                let table = &tables[c.min(1)];
                let rows: [f32; 64] = std::array::from_fn(|i| (0..8).map(|x| block[i / 8 * 8 + x] * waves[i % 8][x]).sum());
                let all: [i32; 64] = ZIGZAG.map(|z| {
                    let v: f32 = (0..8).map(|y| rows[y * 8 + z % 8] * waves[z / 8][y]).sum();
                    (v / f32::from(table[z])).round() as i32
                });
                bits.number(&dc, 0, all[0] - last[c]);
                last[c] = all[0];
                let mut zeros = 0;
                for v in &all[1..] {
                    if *v == 0 {
                        zeros += 1;
                        continue;
                    }
                    while zeros > 15 {
                        bits.put(ac[0xF0].0, ac[0xF0].1);
                        zeros -= 16;
                    }
                    bits.number(&ac, zeros, *v);
                    zeros = 0;
                }
                if zeros > 0 {
                    bits.put(ac[0].0, ac[0].1);
                }
            }
        }
    }
    bits.put(0x7F, 7);
    bits.out.extend([0xFF, 0xD9]);
    Some(bits.out)
}

/// The same, as good as it can be in `most` bytes.
pub fn within(rgb: &[u8], w: usize, h: usize, most: usize) -> Option<Vec<u8>> {
    [88, 78, 65, 50, 35, 20].iter().find_map(|q| encode(rgb, w, h, *q).filter(|j| j.len() <= most))
}

/// The bits of a picture, one after the other; none at its end.
struct Read<'a> {
    of: &'a [u8],
    at: usize,
    held: u32,
    n: u32,
}

impl Read<'_> {
    fn bit(&mut self) -> Option<u32> {
        if self.n == 0 {
            let byte = *self.of.get(self.at)?;
            self.at += 1;
            if byte == 0xFF {
                // Never a mark inside the picture: ours has none.
                if self.of.get(self.at) != Some(&0) {
                    return None;
                }
                self.at += 1;
            }
            (self.held, self.n) = (byte.into(), 8);
        }
        self.n -= 1;
        Some(self.held >> self.n & 1)
    }

    fn says(&mut self, t: &Codes) -> Option<u8> {
        let (mut code, mut first, mut before) = (0u32, 0u32, 0usize);
        for n in t.counts {
            code = code << 1 | self.bit()?;
            if code < first + u32::from(n) {
                return t.says.get(before + (code - first) as usize).copied();
            }
            before += usize::from(n);
            first = (first + u32::from(n)) << 1;
        }
        None
    }

    fn number(&mut self, size: u8) -> Option<i32> {
        if size == 0 {
            return Some(0);
        }
        if size > 15 {
            return None;
        }
        let mut v = 0i32;
        for _ in 0..size {
            v = v << 1 | self.bit()? as i32;
        }
        Some(if v < 1 << (size - 1) { v - (1 << size) + 1 } else { v })
    }
}

#[derive(Default)]
struct Codes {
    counts: [u8; 16],
    says: Vec<u8>,
}

/// The colours of what [`encode`] wrote, with its width and height; `None`: it is anything else, or
/// larger than `most` points.
pub fn decode(jpeg: &[u8], most: usize) -> Option<(Vec<u8>, usize, usize)> {
    let mut at = 2;
    let (mut tables, mut codes) = ([[0f32; 64]; 2], <[Codes; 4]>::default());
    let (mut w, mut h) = (0usize, 0usize);
    if !jpeg.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    loop {
        let head = jpeg.get(at..at + 4)?;
        let long = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let part = jpeg.get(at + 4..at + 2 + long)?;
        at += 2 + long;
        match (head[0], head[1]) {
            (0xFF, 0xDB) => {
                let (to, from) = (tables.get_mut(usize::from(*part.first()?))?, part.get(1..65)?);
                ZIGZAG.iter().zip(from).for_each(|(z, v)| to[*z] = f32::from(*v));
            }
            (0xFF, 0xC4) => {
                let i = match part.first()? {
                    n @ (0 | 1) => usize::from(*n),
                    n @ (0x10 | 0x11) => usize::from(n - 0x10) + 2,
                    _ => return None,
                };
                codes[i] = Codes { counts: part.get(1..17)?.try_into().ok()?, says: part.get(17..)?.to_vec() };
            }
            (0xFF, 0xC0) => {
                h = usize::from(u16::from_be_bytes([*part.get(1)?, *part.get(2)?]));
                w = usize::from(u16::from_be_bytes([*part.get(3)?, *part.get(4)?]));
                let whole = [8, 11, 14].iter().zip([7usize, 10, 13]).all(|(t, s)| part.get(s) == Some(&0x11) && part.get(*t).is_some());
                if part.first() != Some(&8) || part.get(5) != Some(&3) || !whole || w == 0 || h == 0 || w * h > most {
                    return None;
                }
            }
            (0xFF, 0xDA) => break,
            (0xFF, 0xE0..=0xEF | 0xFE) => {}
            _ => return None,
        }
    }
    if w == 0 {
        return None;
    }
    let waves: [[f32; 8]; 8] = std::array::from_fn(|u| {
        std::array::from_fn(|x| {
            let k = if u == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
            0.5 * k * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos()
        })
    });
    let mut bits = Read { of: jpeg, at, held: 0, n: 0 };
    let (mut last, mut out) = ([0i32; 3], vec![0u8; w * h * 3]);
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let mut blocks = [[0f32; 64]; 3];
            for (c, block) in blocks.iter_mut().enumerate() {
                let table = &tables[c.min(1)];
                // One pair of codes serves the three colours.
                let size = bits.says(&codes[0])?;
                last[c] = last[c].checked_add(bits.number(size)?)?;
                let mut waves_of = [0f32; 64];
                waves_of[0] = last[c] as f32 * table[0];
                let mut i = 1;
                while i < 64 {
                    let said = bits.says(&codes[2])?;
                    let (run, size) = (usize::from(said >> 4), said & 15);
                    match (run, size) {
                        (0, 0) => break,
                        (15, 0) => i += 16,
                        (_, 0) => return None,
                        _ => {
                            i += run;
                            let z = *ZIGZAG.get(i)?;
                            waves_of[z] = bits.number(size)? as f32 * table[z];
                            i += 1;
                        }
                    }
                }
                let rows: [f32; 64] = std::array::from_fn(|i| (0..8).map(|v| waves_of[v * 8 + i % 8] * waves[v][i / 8]).sum());
                *block = std::array::from_fn(|i| (0..8).map(|u| rows[i / 8 * 8 + u] * waves[u][i % 8]).sum());
            }
            for i in 0..64 {
                let (x, y) = (bx + i % 8, by + i / 8);
                if x < w && y < h {
                    let (l, b, r) = (blocks[0][i] + 128.0, blocks[1][i], blocks[2][i]);
                    let rgb = [l + 1.402 * r, l - 0.344_136 * b - 0.714_136 * r, l + 1.772 * b];
                    out[(y * w + x) * 3..][..3].copy_from_slice(&rgb.map(|v| v.round().clamp(0.0, 255.0) as u8));
                }
            }
        }
    }
    Some((out, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize) -> Vec<u8> {
        (0..w * h).flat_map(|i| [(i % w * 255 / w) as u8, (i / w * 255 / h) as u8, if (i % w / 9 + i / w / 9) % 2 == 0 { 220 } else { 40 }]).collect()
    }

    #[test]
    fn what_is_written_is_read_again_and_nothing_else_is() {
        for (w, h) in [(125, 70), (480, 300), (8, 8), (1, 1)] {
            let rgb = picture(w, h);
            let jpeg = encode(&rgb, w, h, 95).unwrap();
            let (back, bw, bh) = decode(&jpeg, 480 * 300).unwrap();
            assert_eq!((bw, bh, back.len()), (w, h, rgb.len()));
            let off = rgb.iter().zip(&back).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>() as f32 / rgb.len() as f32;
            assert!(off < 6.0, "{w}x{h}: {off} on average");
        }
        // Whatever is cut or changed in one: read or not, and it never goes wrong.
        let jpeg = encode(&picture(24, 16), 24, 16, 80).unwrap();
        assert!(decode(&jpeg, 24 * 16 - 1).is_none() && decode(b"", 9).is_none() && decode(b"\x89PNG", 9_999).is_none());
        for n in 0..jpeg.len() - 2 {
            assert!(decode(&jpeg[..n], 1 << 20).is_none() || n > jpeg.len() - 6);
        }
        for i in 0..jpeg.len() {
            for v in [0, 0x11, 0xFF, jpeg[i] ^ 0x40] {
                let mut bad = jpeg.clone();
                bad[i] = v;
                let _ = decode(&bad, 1 << 12);
            }
        }
    }

    /// `LARP_JPEG_OUT=<dir>`: one to look at, and to read with something else.
    #[test]
    fn a_picture_has_its_size_and_its_tables() {
        let (w, h) = (125, 70);
        let jpeg = encode(&picture(w, h), w, h, 90).unwrap();
        if let Some(dir) = std::env::var_os("LARP_JPEG_OUT").map(std::path::PathBuf::from) {
            std::fs::write(dir.join("home.jpg"), &jpeg).unwrap();
            let raw: Vec<String> = picture(w, h).iter().map(u8::to_string).collect();
            std::fs::write(dir.join("home.txt"), raw.join(" ")).unwrap();
        }
        // Each part says how long it is, up to the picture itself.
        let (mut at, mut marks) = (2, Vec::new());
        while marks.last() != Some(&0xDA) {
            assert_eq!(jpeg[at], 0xFF);
            marks.push(jpeg[at + 1]);
            if jpeg[at + 1] == 0xC0 {
                assert_eq!(jpeg[at + 5..at + 9], [0, h as u8, 0, w as u8]);
            }
            at += 2 + usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
        }
        assert_eq!(marks, [0xE0, 0xDB, 0xDB, 0xC0, 0xC4, 0xC4, 0xDA]);
        let body = &jpeg[at..jpeg.len() - 2];
        assert!(body.windows(2).all(|b| b[0] != 0xFF || b[1] == 0) && jpeg.ends_with(&[0xFF, 0xD9]));
        // Each code is its own, none the start of another.
        for (counts, says) in [(&DC_COUNTS, &DC_SAYS[..]), (&AC_COUNTS, &AC_SAYS[..])] {
            assert_eq!(counts.iter().map(|n| usize::from(*n)).sum::<usize>(), says.len());
            let all: Vec<_> = codes(counts, says).into_iter().filter(|c| c.1 > 0).collect();
            assert_eq!(all.len(), says.len());
            for (i, (a, la)) in all.iter().enumerate() {
                assert!(all.iter().enumerate().all(|(j, (b, lb))| i == j || lb < la || b >> (lb - la) != *a));
            }
        }
    }

    #[test]
    fn it_is_kept_within_a_size() {
        let mut seed = 7u32;
        let noise: Vec<u8> = (0..960 * 540 * 3)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8 / 4 + 90
            })
            .collect();
        let j = within(&noise, 960, 540, 400 << 10).unwrap();
        assert!(j.len() <= 400 << 10 && j.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!(encode(&noise, 960, 541, 90).is_none() && encode(&[], 0, 0, 90).is_none());
    }
}
