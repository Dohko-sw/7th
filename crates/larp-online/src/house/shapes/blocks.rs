//! One part of a shape as the title keeps a part: its corners and its faces in clusters, as two
//! blocks made over the template's own (their formats: FasterMP's `grow.rs` and `swaps.rs`,
//! GPL-3.0, measured there on the title's models).
//!
//! The corner block is a header of 128 bytes (where each plane starts, the box the places are kept
//! in) and five planes: places, normals, surface, and the picture's place twice. The face block is
//! three counts, 16 bytes a cluster (its sphere, for culling), a word a face, and a remap.

use std::collections::HashMap;

use seventh_house::shape::{Corner, Part, Skin, Solid};

pub(super) const CLUSTER_CORNERS: usize = 126;
pub(super) const CLUSTER_FACES: usize = 76;
const MOST_CLUSTERS: usize = 2048;
/// Starts are 16 bits in a cluster, and so is the remap.
const MOST: usize = 65_535;
const HEADER: usize = 128;
/// The header's slot for x, y and z (its step four further), where the word at `AXIS_WORD` is 1.
const AXIS_SLOT: [usize; 3] = [1, 2, 0];
const AXIS_WORD: usize = 0x6C;

/// A part ready for the title, but for what comes from the template's own block.
#[derive(Clone)]
pub(crate) struct Blocks {
    pub(crate) mark: u64,
    /// [`drawn_as`] of it.
    pub(crate) geo: u64,
    pub(crate) skin: Skin,
    corners: Vec<Corner>,
    pub(crate) solids: Vec<Solid>,
    pub(crate) low: [f32; 3],
    pub(crate) high: [f32; 3],
    /// Which corner each of the block's is; the corners and faces of each cluster; the faces, by
    /// corner of their cluster.
    slots: Vec<u32>,
    clusters: Vec<(usize, usize)>,
    faces: Vec<[u8; 3]>,
    /// The counts its blocks are filled up to, for a part that is to take other corners once it is
    /// loaded. `low` and `high` are then the room's.
    room: Option<[u32; 3]>,
}

/// The same for two parts that draw the same, whatever one bumps into.
pub(crate) fn drawn_as(part: &Part) -> u64 {
    let seed = match part.skin {
        Skin::Black => 1,
        Skin::Night => 2,
        Skin::Finish(id) => 3 + u64::from(id),
        Skin::Grey(tone) => 1_000 + u64::from(tone),
        Skin::Made => 2_000,
    };
    let mix = |h: u64, w: u32| (h.rotate_left(5) ^ u64::from(w)).wrapping_mul(0x517C_C1B7_2722_0A95);
    let corners = part.corners.iter().flat_map(|c| c.at.iter().chain(&c.normal).chain(&c.uv));
    let h = corners.fold(seed, |h, v| mix(h, v.to_bits()));
    let h = part.faces.iter().flatten().fold(mix(h, part.corners.len() as u32), |h, &i| mix(h, i));
    // 0 says nothing is known.
    (h ^ h >> 32).max(1)
}

/// Counts of clusters, faces and corners, and a box, that parts still to come fit in: what the
/// title was told of a loaded model does not change with what is in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Room {
    counts: [u32; 3],
    low: [f32; 3],
    high: [f32; 3],
}

/// What a cluster to spare has on average: corners, then faces. Half of what it takes, so that the
/// same clusters fill up whatever is left when a part grows or shrinks.
const SPARE: (u32, u32) = (62, 38);
const LEAST_SPARE: u32 = 16;

impl Room {
    /// For this part and half as much again, less if the title does not take so much in one, in a box
    /// at least that large. `None`: there is nothing to spare.
    pub(crate) fn around(b: &Blocks, low: [f32; 3], high: [f32; 3]) -> Option<Room> {
        let counts = Room::counts(b)?;
        let (low, high) = (std::array::from_fn(|a| low[a].min(b.low[a])), std::array::from_fn(|a| high[a].max(b.high[a])));
        Some(Room { counts, low, high })
    }

    fn counts(b: &Blocks) -> Option<[u32; 3]> {
        let [k, t, n] = b.used();
        let mut more = LEAST_SPARE.max(k / 2);
        while more >= LEAST_SPARE {
            let counts = [k + more, t + SPARE.1 * more, n + SPARE.0 * more];
            if counts[0] as usize <= MOST_CLUSTERS && counts[1..].iter().all(|&c| c as usize <= MOST) {
                return Some(counts);
            }
            more = more * 3 / 4;
        }
        None
    }

    /// The clusters that fill up what the part leaves: how many, their faces and their corners.
    fn left(&self, b: &Blocks) -> Option<[u32; 3]> {
        let used = b.used();
        let mut left = [0; 3];
        for i in 0..3 {
            left[i] = self.counts[i].checked_sub(used[i])?;
        }
        let [k, t, n] = left;
        let fills = (k..=k * CLUSTER_FACES as u32).contains(&t) && (4 * k..=k * CLUSTER_CORNERS as u32).contains(&n);
        let inside = (0..3).all(|a| self.low[a] <= b.low[a] && b.high[a] <= self.high[a]);
        (fills && inside).then_some(left)
    }

    pub(crate) fn takes(&self, b: &Blocks) -> bool {
        self.left(b).is_some()
    }

    /// Whether the part fits and there is still a third to spare of what a new room would have.
    pub(crate) fn easy(&self, b: &Blocks) -> bool {
        let new = Room::counts(b).map_or(0, |c| c[0] - b.used()[0]);
        self.left(b).is_some_and(|[k, ..]| k * 3 >= new)
    }
}

impl Blocks {
    fn used(&self) -> [u32; 3] {
        [self.clusters.len() as u32, self.faces.len() as u32, self.slots.len() as u32]
    }

    /// The same in a room, without what one bumps into. `None`: it does not fit.
    pub(crate) fn in_room(mut self, room: &Room) -> Option<Blocks> {
        room.left(&self)?;
        self.solids.clear();
        (self.low, self.high, self.room) = (room.low, room.high, Some(room.counts));
        Some(self)
    }

    /// `Err`: more than the title takes in one part.
    pub(crate) fn new(part: Part) -> Result<Blocks, String> {
        let (low, high) = part.bounds();
        let (mark, geo) = (part.mark(), drawn_as(&part));
        let mut b = Blocks {
            mark,
            geo,
            skin: part.skin,
            corners: part.corners,
            solids: part.solids,
            low,
            high,
            slots: Vec::new(),
            clusters: Vec::new(),
            faces: Vec::with_capacity(part.faces.len()),
            room: None,
        };
        if part.faces.is_empty() || part.faces.iter().flatten().any(|&i| i as usize >= b.corners.len()) {
            return Err("a part without faces, or a face without its corners".into());
        }
        // In the order they were drawn, wall by wall: neighbours are together already.
        let mut seen: Vec<(u32, u8)> = vec![(0, 0); b.corners.len()];
        let (mut cluster, mut first, mut faces) = (1u32, 0, 0);
        for f in &part.faces {
            let fresh = f.iter().filter(|&&i| seen[i as usize].0 != cluster).count();
            // One less than it holds: its count is made even.
            if faces == CLUSTER_FACES || b.slots.len() - first + fresh > CLUSTER_CORNERS - 1 {
                b.close(first, faces);
                (cluster, first, faces) = (cluster + 1, b.slots.len(), 0);
            }
            b.faces.push(f.map(|i| {
                let s = &mut seen[i as usize];
                if s.0 != cluster {
                    *s = (cluster, (b.slots.len() - first) as u8);
                    b.slots.push(i);
                }
                s.1
            }));
            faces += 1;
        }
        b.close(first, faces);
        b.check()?;
        Ok(b)
    }

    fn close(&mut self, first: usize, faces: usize) {
        let fill = self.slots[first];
        while self.slots.len() - first < 4 || !(self.slots.len() - first).is_multiple_of(2) {
            self.slots.push(fill);
        }
        self.clusters.push((self.slots.len() - first, faces));
    }

    fn check(&self) -> Result<(), String> {
        if self.clusters.len() > MOST_CLUSTERS || self.slots.len() > MOST || self.faces.len() > MOST {
            return Err(format!(
                "a part of {} corners, {} faces and {} clusters is more than the game takes",
                self.slots.len(),
                self.faces.len(),
                self.clusters.len()
            ));
        }
        Ok(())
    }

    /// Clusters, faces and corners once there are at least `corners` of them (the title may still
    /// read the template's number): clusters of one empty face fill up.
    fn padded(&self, corners: usize) -> Result<Clusters, String> {
        let mut c = Clusters { slots: self.slots.clone(), clusters: self.clusters.clone(), faces: self.faces.clone() };
        if let Some([k, t, n]) = self.room {
            let [mut left, mut faces, mut more] = [k as usize - c.clusters.len(), t as usize - c.faces.len(), n as usize - c.slots.len()];
            while left > 0 {
                left -= 1;
                let (nt, nv) = ((faces - left).min(CLUSTER_FACES), (more - 4 * left).min(CLUSTER_CORNERS));
                (faces, more) = (faces - nt, more - nv);
                c.slots.extend(std::iter::repeat_n(self.slots[0], nv));
                c.faces.extend(std::iter::repeat_n([0; 3], nt));
                c.clusters.push((nv, nt));
            }
            if c.slots.len() < corners {
                return Err("a room smaller than the template".into());
            }
        }
        while c.slots.len() < corners {
            let take = (corners - c.slots.len()).clamp(4, CLUSTER_CORNERS).next_multiple_of(2);
            c.slots.extend(std::iter::repeat_n(self.slots[0], take));
            c.faces.push([0; 3]);
            c.clusters.push((take, 1));
        }
        if c.clusters.len() > MOST_CLUSTERS || c.slots.len() > MOST {
            return Err("no room for the empty clusters".into());
        }
        Ok(c)
    }

    /// Both blocks over the template's corner block.
    pub(crate) fn over(&self, stock: &[u8]) -> Result<Made, String> {
        let layout = Layout::of(stock)?;
        let c = self.padded(layout.corners)?;
        let corners = self.corner_block(&c, stock, &layout);
        let counts = [c.clusters.len() as u32, c.faces.len() as u32, c.slots.len() as u32];
        Ok(Made { corners, faces: self.face_block(&c, counts), counts, stock_corners: layout.corners as u32 })
    }

    fn corner_block(&self, c: &Clusters, stock: &[u8], layout: &Layout) -> Vec<u8> {
        let n = c.slots.len();
        let mut out = stock[..HEADER].to_vec();
        for (k, w) in starts(n).into_iter().enumerate() {
            put(&mut out, 4 * k, w);
        }
        put(&mut out, AXIS_WORD, 1);
        let mut step = [0f32; 3];
        for a in 0..3 {
            step[a] = ((self.high[a] - self.low[a]) / most(a)).max(1e-7) * 1.0001;
            put(&mut out, 96 + 4 * AXIS_SLOT[a], self.low[a].to_bits());
            put(&mut out, 96 + 4 * (AXIS_SLOT[a] + 4), step[a].to_bits());
        }
        out.resize((HEADER + 24 * n).max(stock.len()).next_multiple_of(16), 0);
        // What we do not know of a corner (the top of its normal's word, its surface) is that of
        // the template's corner that looks most nearly the same way.
        let theirs: Vec<(u32, u32)> =
            (0..layout.corners).map(|i| (word(stock, layout.normals + 4 * i), word(stock, layout.surface + 4 * i))).collect();
        let mut alike: HashMap<u32, (u32, u32)> = HashMap::new();
        for (i, &slot) in c.slots.iter().enumerate() {
            let k = &self.corners[slot as usize];
            let q: [u64; 3] = std::array::from_fn(|a| {
                let v = (f64::from(k.at[a]) - f64::from(self.low[a])) / f64::from(step[a]);
                v.round().clamp(0.0, f64::from(most(a))) as u64
            });
            out[HEADER + 8 * i..HEADER + 8 * i + 8].copy_from_slice(&pack(q).to_le_bytes());
            let o = oct(k.normal);
            let (normal, surface) = *alike.entry(o).or_insert_with(|| {
                let off = |w: u32| (w & 1023).abs_diff(o & 1023) + (w >> 10 & 1023).abs_diff(o >> 10 & 1023);
                theirs.iter().copied().min_by_key(|t| off(t.0)).unwrap_or_default()
            });
            put(&mut out, HEADER + 8 * n + 4 * i, normal & !0xF_FFFF | o);
            put(&mut out, HEADER + 12 * n + 4 * i, surface);
            let uv = uv_word(k.uv);
            put(&mut out, HEADER + 16 * n + 4 * i, uv);
            put(&mut out, HEADER + 20 * n + 4 * i, uv);
        }
        out
    }

    fn face_block(&self, c: &Clusters, [k, t, n]: [u32; 3]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + 16 * k as usize + 4 * t as usize + 2 * n as usize + 2);
        let mut add = |w: u32| out.extend_from_slice(&w.to_le_bytes());
        [0x8000_0000 | k, t, n].into_iter().for_each(&mut add);
        let (mut vi, mut ti) = (0, 0);
        for &(nv, nt) in &c.clusters {
            let [radius, b0, b1] = sphere(c.slots[vi..vi + nv].iter().map(|&i| self.corners[i as usize].at));
            [radius | (nt as u32 - 1) << 7 | (nv as u32 - 1), (vi | ti << 16) as u32, b0, b1].into_iter().for_each(&mut add);
            (vi, ti) = (vi + nv, ti + nt);
        }
        let mut faces = c.faces.iter();
        for (i, &(_, nt)) in c.clusters.iter().enumerate() {
            for f in faces.by_ref().take(nt) {
                // Ours are clockwise from outside, the title's the other way round.
                add((i as u32) << 21 | u32::from(f[1]) << 14 | u32::from(f[2]) << 7 | u32::from(f[0]));
            }
        }
        for i in 0..n as u16 {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out.resize(out.len().next_multiple_of(16), 0);
        out
    }
}

struct Clusters {
    slots: Vec<u32>,
    clusters: Vec<(usize, usize)>,
    faces: Vec<[u8; 3]>,
}

/// The two blocks, and the clusters, faces and corners the title's table is told.
pub(crate) struct Made {
    pub(crate) corners: Vec<u8>,
    pub(crate) faces: Vec<u8>,
    pub(super) counts: [u32; 3],
    pub(super) stock_corners: u32,
}

/// A template's face block with every face a point: for corners of ours whose faces are refused.
pub(super) fn blank(faces: &[u8]) -> Option<Vec<u8>> {
    if faces.len() < 12 {
        return None;
    }
    let (k, t) = ((word(faces, 0) ^ 0x8000_0000) as usize, word(faces, 4) as usize);
    let start = 12 + 16 * k;
    if !(1..=MOST_CLUSTERS).contains(&k) || t > MOST || start + 4 * t > faces.len() {
        return None;
    }
    let mut out = faces.to_vec();
    for i in 0..t {
        let w = word(&out, start + 4 * i) & !0x1F_FFFF;
        put(&mut out, start + 4 * i, w);
    }
    Some(out)
}

/// Where the planes of the template's corner block are.
struct Layout {
    corners: usize,
    normals: usize,
    surface: usize,
}

impl Layout {
    fn of(b: &[u8]) -> Result<Layout, String> {
        let odd = || "the template's corners are not laid out as expected".to_owned();
        if b.len() < HEADER + 24 || !(word(b, 8) >> 7).is_multiple_of(8) {
            return Err(odd());
        }
        let normals = (word(b, 8) >> 7) as usize;
        let n = normals.checked_sub(HEADER).ok_or_else(odd)? / 8;
        if !(3..=MOST).contains(&n) || (0..8).any(|k| word(b, 4 * k) != starts(n)[k]) || HEADER + 24 * n > b.len() {
            return Err(odd());
        }
        Ok(Layout { corners: n, normals, surface: HEADER + 12 * n })
    }
}

/// The header's words for `n` corners: each plane's start and format.
fn starts(n: usize) -> [u32; 8] {
    let d = |at: usize, format: u32| (at as u32) << 7 | format;
    [
        d(HEADER, 0x42),
        d(HEADER + 12 * n, 0x26),
        d(HEADER + 8 * n, 0x21),
        d(HEADER + 16 * n, 0x28),
        d(HEADER + 20 * n, 0x28),
        0,
        0,
        0,
    ]
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn put(b: &mut [u8], at: usize, w: u32) {
    b[at..at + 4].copy_from_slice(&w.to_le_bytes());
}

/// y is kept in 16 bits, the others in 24.
fn most(axis: usize) -> f32 {
    if axis == 1 { 65_535.0 } else { 16_777_215.0 }
}

fn pack([x, y, z]: [u64; 3]) -> u64 {
    y << 48 | (x >> 8) << 32 | z << 8 | (x & 255)
}

/// A direction folded onto a square, ten bits a side.
fn oct([x, y, z]: [f32; 3]) -> u32 {
    let len = x.abs() + y.abs() + z.abs();
    let (x, y) = (x / len, y / len);
    let (x, y) = if z < 0.0 { ((1.0 - y.abs()).copysign(x), (1.0 - x.abs()).copysign(y)) } else { (x, y) };
    let ten = |v: f32| ((1.0 + v) * 512.0).round().clamp(0.0, 1023.0) as u32;
    ten(x) | ten(y) << 10
}

fn uv_word([u, v]: [f32; 2]) -> u32 {
    let half = |x: f32| u32::from((x * 8192.0).round().clamp(-32_768.0, 32_767.0) as i16 as u16);
    half(u) | half(v) << 16
}

/// A cluster's sphere as the title's cull reads it: the radius (a half float, bits 16 up), then the
/// centre in steps of a scale. It holds every corner, or the cluster vanishes in view.
fn sphere(points: impl Iterator<Item = [f32; 3]>) -> [u32; 3] {
    let points: Vec<[f32; 3]> = points.collect();
    let (mut low, mut high, mut size) = ([f32::MAX; 3], [f32::MIN; 3], 0f32);
    for p in &points {
        for a in 0..3 {
            low[a] = low[a].min(p[a]);
            high[a] = high[a].max(p[a]);
            size = size.max(p[a].abs());
        }
    }
    let middle: [f32; 3] = std::array::from_fn(|a| (low[a] + high[a]) / 2.0);
    let scale = |e: u32| (128u32 << e) as f32;
    let reach = middle.iter().fold(0f32, |m, v| m.max(v.abs()));
    let e = (0..15).find(|&e| reach <= scale(e)).unwrap_or(15);
    let field = middle.map(|v| ((v / scale(e) + 1.0) * 2047.5).round().clamp(0.0, 4095.0) as u32);
    let centre = field.map(|f| centre_of(f, scale(e)));
    let far = points.iter().map(|p| (0..3).map(|a| (p[a] - centre[a]).powi(2)).sum::<f32>().sqrt()).fold(0f32, f32::max);
    [half_up(far * 1.001 + size / 16_384.0 + 0.001) << 16, e << 28 | field[1] << 12 | field[0], field[2]]
}

fn centre_of(field: u32, scale: f32) -> f32 {
    scale * f32::from_bits(0x3A00_0801) * field as f32 - scale
}

/// A half float at least `v`.
fn half_up(v: f32) -> u32 {
    if v.is_nan() || v > 65_504.0 {
        return 0x7BFF;
    }
    let bits = v.max(1.0 / 16_384.0).to_bits();
    let whole = (bits >> 13) - ((127 - 15) << 10) + u32::from(bits & 0x1FFF != 0);
    whole.min(0x7BFF)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use seventh_house::{Plan, shape};

    /// The template's corner block as far as its form goes: 46 corners, their words our own.
    pub(crate) fn stock() -> Vec<u8> {
        let n = 46;
        let mut b = vec![0u8; HEADER + 24 * n];
        for (k, w) in starts(n).into_iter().enumerate() {
            put(&mut b, 4 * k, w);
        }
        put(&mut b, AXIS_WORD, 1);
        for i in 0..n {
            let up = i % 2 == 0;
            put(&mut b, HEADER + 8 * n + 4 * i, 0x9000_0000 | oct([0.0, 0.0, if up { 1.0 } else { -1.0 }]));
            put(&mut b, HEADER + 12 * n + 4 * i, if up { 0xAA } else { 0xBB });
        }
        b
    }

    /// A template's face block: one cluster, one face.
    pub(in super::super) fn stock_faces() -> Vec<u8> {
        let mut b = Vec::new();
        for w in [0x8000_0001u32, 1, 46, 0x1234_0000 | 45, 0, 0xAAAA, 0xBBBB, 0x0002_0100] {
            b.extend_from_slice(&w.to_le_bytes());
        }
        for i in 0..46u16 {
            b.extend_from_slice(&i.to_le_bytes());
        }
        b
    }

    pub(in super::super) fn parts() -> Vec<Part> {
        shape::build(&Plan::default()).parts
    }

    fn half(h: u32) -> f32 {
        f32::from_bits(((h & 0x7FFF) << 13) + ((127 - 15) << 23))
    }

    /// Where the corners of a corner block are.
    pub(crate) fn places(c: &[u8]) -> Vec<[f32; 3]> {
        let corner = |u: &[u8; 8]| {
            let u = u64::from_le_bytes(*u);
            let q = [((u >> 32) & 0xFFFF) << 8 | (u & 255), u >> 48, (u >> 8) & 0xFF_FFFF];
            let real = |k: usize| f64::from(f32::from_bits(word(c, 96 + 4 * k)));
            std::array::from_fn(|a| (real(AXIS_SLOT[a]) + real(AXIS_SLOT[a] + 4) * q[a] as f64) as f32)
        };
        c[HEADER..HEADER + (c.len() - HEADER) / 3].as_chunks().0.iter().map(corner).collect()
    }

    /// The faces the title draws from two blocks: their corners' places and picture places.
    fn drawn(made: &Made) -> Vec<[([f32; 3], [f32; 2]); 3]> {
        let (c, f) = (&made.corners, &made.faces);
        let n = made.counts[2] as usize;
        let at = places(c);
        let corner = |i: usize| {
            let uv = word(c, HEADER + 16 * n + 4 * i);
            (at[i], [uv as i16 as f32 / 8192.0, (uv >> 16) as i16 as f32 / 8192.0])
        };
        let k = made.counts[0] as usize;
        let mut out = Vec::new();
        for i in 0..made.counts[1] as usize {
            let w = word(f, 12 + 16 * k + 4 * i);
            let head = 12 + 16 * (w >> 21) as usize;
            let (nv, first) = ((word(f, head) & 127) + 1, word(f, head + 4) & 0xFFFF);
            let [a, b, c] = [w & 127, w >> 7 & 127, w >> 14 & 127];
            assert!(a < nv && b < nv && c < nv);
            // Turned back to our own order.
            out.push([a, c, b].map(|v| corner((first + v) as usize)));
        }
        out
    }

    #[test]
    fn what_the_title_reads_in_the_blocks_is_the_part() {
        for part in parts() {
            let made = Blocks::new(part.clone()).unwrap().over(&stock()).unwrap();
            assert_eq!(made.stock_corners, 46);
            let faces = drawn(&made);
            assert!(faces.len() >= part.faces.len());
            for (f, d) in part.faces.iter().zip(&faces) {
                for (&i, (at, uv)) in f.iter().zip(d) {
                    let c = &part.corners[i as usize];
                    assert!((0..3).all(|a| (c.at[a] - at[a]).abs() < 0.002), "{:?} {at:?}", c.at);
                    assert!((0..2).all(|a| (c.uv[a] - uv[a]).abs() < 0.001), "{:?} {uv:?}", c.uv);
                }
            }
            assert!(faces[part.faces.len()..].iter().all(|f| f[0].0 == f[1].0 && f[1].0 == f[2].0), "what fills up is a point");
            assert!(made.corners.len().is_multiple_of(16) && made.faces.len().is_multiple_of(16));
        }
    }

    #[test]
    fn clusters_keep_the_titles_limits_and_their_sphere_holds_them() {
        let mut plan = Plan::default();
        let first = plan.walls[0];
        plan.walls.extend((0..60).map(|i| {
            let mut w = first;
            (w.a, w.b) = ([-300, -380 + i * 12], [300, -380 + i * 12]);
            w.thick = 5;
            w
        }));
        for part in shape::build(&plan).parts {
            let b = Blocks::new(part).unwrap();
            let made = b.over(&stock()).unwrap();
            let [k, t, n] = made.counts;
            let (mut vi, mut ti) = (0, 0);
            for i in 0..k as usize {
                let w: [u32; 4] = std::array::from_fn(|j| word(&made.faces, 12 + 16 * i + 4 * j));
                let (nv, nt) = ((w[0] & 127) + 1, (w[0] >> 7 & 127) + 1);
                assert!((4..=126).contains(&nv) && nv % 2 == 0 && nt <= 76);
                assert_eq!(w[1], vi | ti << 16);
                let scale = (128u32 << (w[2] >> 28)) as f32;
                let centre = [w[2] & 0xFFF, w[2] >> 12 & 0xFFF, w[3] & 0xFFF].map(|f| centre_of(f, scale));
                for s in vi..vi + nv {
                    // Those that fill up are copies of the first.
                    let at = b.slots.get(s as usize).map_or(b.corners[b.slots[0] as usize].at, |&c| b.corners[c as usize].at);
                    let far = (0..3).map(|a| (at[a] - centre[a]).powi(2)).sum::<f32>().sqrt();
                    assert!(far <= half(w[0] >> 16), "{far} {}", half(w[0] >> 16));
                }
                (vi, ti) = (vi + nv, ti + nt);
            }
            assert_eq!((vi, ti), (n, t));
        }
    }

    #[test]
    fn a_corner_takes_its_unknown_words_from_the_one_that_looks_its_way() {
        let part = parts().remove(0);
        let b = Blocks::new(part).unwrap();
        let made = b.over(&stock()).unwrap();
        let n = made.counts[2] as usize;
        for (i, &s) in b.slots.iter().enumerate() {
            let z = b.corners[s as usize].normal[2];
            let surface = word(&made.corners, HEADER + 12 * n + 4 * i);
            if z.abs() > 0.9 {
                assert_eq!(surface, if z > 0.0 { 0xAA } else { 0xBB });
            }
            assert_eq!(word(&made.corners, HEADER + 8 * n + 4 * i) >> 28, 9);
        }
    }

    #[test]
    fn whatever_is_drawn_in_a_room_has_its_counts_its_box_and_nothing_more_to_see() {
        let part = |walls: i32| {
            let mut plan = Plan::default();
            let first = plan.walls[0];
            plan.walls.extend((0..walls).map(|i| {
                let mut w = first;
                (w.a, w.b, w.thick) = ([-300, -380 + i * 12], [300, -380 + i * 12], 5);
                w
            }));
            shape::build_as(&plan, &[], true).parts.into_iter().max_by_key(|p| p.faces.len()).unwrap()
        };
        let blocks = |walls| Blocks::new(part(walls)).unwrap();
        let room = Room::around(&blocks(30), [-31.0; 3], [31.0; 3]).unwrap();
        let first = blocks(30).in_room(&room).unwrap().over(&stock()).unwrap();
        assert_eq!(first.counts, room.counts);
        for walls in [0, 1, 7, 29, 30, 31, 38] {
            let b = blocks(walls).in_room(&room).unwrap_or_else(|| panic!("{walls} walls do not fit in the room of 30"));
            let made = b.over(&stock()).unwrap();
            assert_eq!(made.counts, first.counts);
            assert_eq!((made.corners.len(), made.faces.len()), (first.corners.len(), first.faces.len()));
            assert_eq!((&made.corners[..HEADER], &made.faces[..12]), (&first.corners[..HEADER], &first.faces[..12]));
            let faces = drawn(&made);
            let of = part(walls);
            for (f, d) in of.faces.iter().zip(&faces) {
                for (&i, (at, _)) in f.iter().zip(d) {
                    let c = of.corners[i as usize].at;
                    assert!((0..3).all(|a| (c[a] - at[a]).abs() < 0.001), "{c:?} {at:?}");
                }
            }
            assert!(faces[of.faces.len()..].iter().all(|f| f[0].0 == f[1].0 && f[1].0 == f[2].0));
            let (mut vi, mut ti) = (0, 0);
            for i in 0..made.counts[0] as usize {
                let w: [u32; 2] = std::array::from_fn(|j| word(&made.faces, 12 + 16 * i + 4 * j));
                let (nv, nt) = ((w[0] & 127) + 1, (w[0] >> 7 & 127) + 1);
                assert!((4..=126).contains(&nv) && nv % 2 == 0 && (1..=76).contains(&nt) && w[1] == vi | ti << 16);
                (vi, ti) = (vi + nv, ti + nt);
            }
            assert_eq!([ti, vi], made.counts[1..]);
        }
        assert!(blocks(60).in_room(&room).is_none(), "twice as much");
        assert!(room.easy(&blocks(31)) && !room.easy(&blocks(60)));
        let small = Room { low: [-1.0; 3], ..room };
        assert!(blocks(30).in_room(&small).is_none(), "out of its box");
    }

    #[test]
    fn two_parts_that_differ_by_what_one_bumps_into_draw_the_same() {
        let a = parts().remove(0);
        let mut b = a.clone();
        b.solids.clear();
        assert!(!a.solids.is_empty() && drawn_as(&a) == drawn_as(&b) && a.mark() != b.mark());
        b.corners[0].at[0] += 0.01;
        assert_ne!(drawn_as(&a), drawn_as(&b));
    }

    #[test]
    fn another_template_is_refused() {
        let b = Blocks::new(parts().remove(0)).unwrap();
        assert!(b.over(&[0; 1232]).is_err());
        let mut odd = stock();
        put(&mut odd, 20, 5);
        assert!(b.over(&odd).is_err(), "a sixth plane");
        assert!(b.over(&stock()[..600]).is_err());
        assert_eq!(blank(&stock_faces()).map(|b| word(&b, 28)), Some(0));
        assert!(blank(&[0; 8]).is_none() && blank(&[0; 64]).is_none());
    }

    #[test]
    fn a_half_float_is_never_smaller() {
        for v in [0.0f32, 0.001, 0.5, 0.9999, 1.0, 37.3, 60.0, 65_504.0] {
            let h = half(half_up(v));
            assert!(h >= v && h <= v.max(1.0 / 16_384.0) * 1.002, "{v} {h}");
        }
        assert_eq!(half_up(1e9), 0x7BFF);
    }
}
