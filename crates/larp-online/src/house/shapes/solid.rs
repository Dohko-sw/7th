//! What one stands on and bumps into: boxes, as one bound of the title's put on a model of ours
//! before its first object. Layouts from FasterMP's `collision.rs` (GPL-3.0), read there from the
//! title's own bounds.
//!
//! The title counts who uses a bound and frees it at none: ours start far above that, so they are
//! ours to free, once that count is back where it began.

use std::alloc::{Layout, alloc_zeroed, dealloc};

use seventh_house::shape::Solid;

use super::blocks::Blocks;
use super::mem::{Code, R, at, get, set, writable};
use crate::clothes::Held;

pub(super) const MOST: usize = 384;
const BOX_VTABLE: usize = 0x667_B090;
const COMPOSITE_VTABLE: usize = 0x667_B360;
const ARCHETYPE_VTABLE: usize = 0x662_2850;
/// `(info, 1) -> byte`: a model's physics from the bound its drawable has.
pub(super) const MAKE_ARCHETYPE: Code = Code { name: "the archetype maker", rva: 0xB_7520, bytes: "41 56 56 57 55 53 48 83 EC 20" };
/// Type and include flags of the map's own collision.
const FLAGS: [u32; 2] = [0x3E, 0x1000];
const USED: i32 = 1 << 24;
const HALF_LEAST: f32 = 0.03;
const HALF_BOX: usize = 0x70;
const FREE_AFTER_MS: u64 = 30_000;

/// Our bound in memory of ours, with its boxes, in one block.
pub(super) struct Bound {
    at: *mut u8,
    layout: Layout,
    boxes: usize,
    n: usize,
    /// The physics it was put on.
    archetype: usize,
}

// SAFETY: a block of plain bytes this owns; the title reads it from any thread.
unsafe impl Send for Bound {}

impl Drop for Bound {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with this layout; whoever drops it checked nobody uses it.
        unsafe { dealloc(self.at, self.layout) }
    }
}

impl Bound {
    /// `None`: no box, too many, or no memory. The bound's own box also holds what is drawn: an
    /// object is hidden by it.
    pub(super) fn new(base: usize, blocks: &Blocks) -> Option<Bound> {
        let solids = &blocks.solids;
        let n = solids.len();
        if n == 0 || n > MOST {
            return None;
        }
        let list = 0xB0;
        let now = list + (8 * n).next_multiple_of(16);
        let before = now + 0x40 * n;
        let boxes = before + 0x40 * n;
        let layout = Layout::from_size_align(boxes + HALF_BOX * n, 16).ok()?;
        // SAFETY: a size that is not zero.
        let start = unsafe { alloc_zeroed(layout) };
        if start.is_null() {
            return None;
        }
        let bound = Bound { at: start, layout, boxes, n, archetype: 0 };
        // SAFETY: the block just made, ours alone.
        let b = unsafe { std::slice::from_raw_parts_mut(start, layout.size()) };
        let at = start as usize;
        let mut put = |to: usize, v: &[u8]| b[to..to + v.len()].copy_from_slice(v);
        let (mut lo, mut hi) = (blocks.low, blocks.high);
        for (i, s) in solids.iter().enumerate() {
            put(boxes + HALF_BOX * i, &one(base, s));
            put(list + 8 * i, &(at + boxes + HALF_BOX * i).to_le_bytes());
            let ((sin, cos), (up, flat)) = (s.turn.sin_cos(), s.tilt.sin_cos());
            let c = s.centre;
            // Its own x, y and z: turned around z, then x raised.
            let axes = [[flat * cos, flat * sin, up], [-sin, cos, 0.], [-up * cos, -up * sin, flat]];
            let [x, y, z] = axes;
            let m = [x[0], x[1], x[2], 0., y[0], y[1], y[2], 0., z[0], z[1], z[2], 0., c[0], c[1], c[2], 1.];
            for (k, v) in m.iter().enumerate() {
                put(now + 0x40 * i + 4 * k, &v.to_le_bytes());
                put(before + 0x40 * i + 4 * k, &v.to_le_bytes());
            }
            let h = halves(s);
            let reach: [f32; 3] = std::array::from_fn(|a| (0..3).map(|k| axes[k][a].abs() * h[k]).sum());
            for a in 0..3 {
                lo[a] = lo[a].min(c[a] - reach[a]);
                hi[a] = hi[a].max(c[a] + reach[a]);
            }
        }
        put(0, &(base + COMPOSITE_VTABLE).to_le_bytes());
        put(0x10, &[6, 1]);
        let radius = (0..3).map(|a| ((hi[a] - lo[a]) / 2.0).powi(2)).sum::<f32>().sqrt();
        put(0x14, &radius.to_le_bytes());
        for a in 0..3 {
            put(0x20 + 4 * a, &hi[a].to_le_bytes());
            put(0x30 + 4 * a, &lo[a].to_le_bytes());
            let middle = ((lo[a] + hi[a]) / 2.0).to_le_bytes();
            put(0x40 + 4 * a, &middle);
            put(0x50 + 4 * a, &middle);
        }
        put(0x2C, &0.04f32.to_le_bytes());
        put(0x3C, &USED.to_le_bytes());
        for (off, v) in [(0x70, list), (0x78, now), (0x80, before)] {
            put(off, &(at + v).to_le_bytes());
        }
        put(0x98, &(n as u16).to_le_bytes());
        put(0x9A, &(n as u16).to_le_bytes());
        put(0x9C, &[4]);
        Some(bound)
    }

    fn address(&self) -> usize {
        self.at as usize
    }

    /// Whether nothing of the title has it any more: its count and its boxes' as we set them, and
    /// the physics it was on holding another.
    fn unused(&self) -> bool {
        let at = self.address();
        let count = |b: usize| get::<i32>(b + 0x3C) == Some(USED);
        count(at)
            && (0..self.n).all(|i| count(at + self.boxes + HALF_BOX * i))
            && (self.archetype == 0 || get::<usize>(self.archetype + 0x20).is_some_and(|b| b != at))
    }
}

fn halves(s: &Solid) -> [f32; 3] {
    s.half.map(|h| h.max(HALF_LEAST))
}

/// A box around its own middle: its place is its matrix's.
fn one(base: usize, s: &Solid) -> [u8; HALF_BOX] {
    let mut b = [0u8; HALF_BOX];
    let h = halves(s);
    let mut put = |to: usize, v: &[u8]| b[to..to + v.len()].copy_from_slice(v);
    put(0, &(base + BOX_VTABLE).to_le_bytes());
    put(0x10, &[3, 0x89]);
    put(0x14, &h.iter().map(|h| h * h).sum::<f32>().sqrt().to_le_bytes());
    put(0x18, &0xC21C_1AECu32.to_le_bytes());
    put(0x1C, &2u32.to_le_bytes());
    for a in 0..3 {
        put(0x20 + 4 * a, &h[a].to_le_bytes());
        put(0x30 + 4 * a, &(-h[a]).to_le_bytes());
    }
    put(0x2C, &0.04f32.to_le_bytes());
    put(0x3C, &USED.to_le_bytes());
    for (i, v) in [0.226f32, 0.0417, 0.226, 0.392].iter().enumerate() {
        put(0x60 + 4 * i, &v.to_le_bytes());
    }
    b
}

/// The vtables the bounds are given point at code of the title.
pub(super) fn vtables_hold(base: usize, code: std::ops::Range<usize>) -> bool {
    [BOX_VTABLE, COMPOSITE_VTABLE, ARCHETYPE_VTABLE].iter().all(|&v| get::<usize>(base + v).is_some_and(|f| code.contains(&f)))
}

/// Puts `bound` on the model of `info`, loaded as `drawable`. A model that comes back from the
/// streamer has kept its physics, with the bound it had: that one is changed too, never made again.
pub(super) fn install(base: usize, info: usize, drawable: usize, bound: &mut Bound) -> R<()> {
    let ours = bound.address();
    let slot = drawable + 0xC8;
    if !(writable(slot, 8, false) && writable(info + 8, 8, false)) {
        return Err("the model cannot be given its collision".into());
    }
    let _held = Held::take(base).ok_or("the title's lock is not there")?;
    let on: usize = at(slot)?;
    let physics = |a: usize| a != 0 && get::<usize>(a) == Some(base + ARCHETYPE_VTABLE) && writable(a + 0x20, 0x10, false);
    let mut archetype: usize = at(info + 8)?;
    if on != 0 && on != ours {
        return Err("the template has collision of its own".into());
    }
    set("model's bound", slot, ours)?;
    if archetype == 0 {
        // SAFETY: compared; on a script thread under the lock, as the title makes its own.
        unsafe { MAKE_ARCHETYPE.call(base, &[info as u64, 1]) }.ok_or("the archetype maker faulted")?;
        archetype = at(info + 8)?;
        if !physics(archetype) || at::<usize>(archetype + 0x20)? != ours {
            return Err("the title made no physics for our model".into());
        }
    } else {
        if !physics(archetype) {
            return Err("the model's physics is of another kind".into());
        }
        // The bound it had is kept until this one is on it (`Bound::unused`).
        if get::<usize>(at(archetype + 0x20)?) != Some(base + COMPOSITE_VTABLE) {
            return Err("the title made the model's physics before its collision".into());
        }
        set("physics' bound", archetype + 0x20, ours)?;
    }
    bound.archetype = archetype;
    set("physics' flags", archetype + 0x28, FLAGS)?;
    if at::<[u32; 2]>(archetype + 0x28)? != FLAGS {
        return Err("the flags of our physics do not hold".into());
    }
    Ok(())
}

/// Bounds no model of ours has any more, until the title has let them go.
#[derive(Default)]
pub(super) struct Old(Vec<(u64, Bound)>);

impl Old {
    pub(super) fn keep(&mut self, now: u64, bound: Bound) {
        self.0.push((now, bound));
    }

    /// Frees those out of use for long enough. How many are left.
    pub(super) fn free(&mut self, base: usize, now: u64) -> usize {
        if self.0.iter().any(|(since, _)| now.saturating_sub(*since) >= FREE_AFTER_MS)
            && let Some(_held) = Held::take(base)
        {
            self.0.retain(|(since, b)| now.saturating_sub(*since) < FREE_AFTER_MS || !b.unused());
        }
        self.0.len()
    }

    /// For good: the client stops, and the title may still have them.
    pub(super) fn leave(&mut self) {
        self.0.drain(..).for_each(|(_, b)| std::mem::forget(b));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::house::shapes::blocks::tests::parts;
    use seventh_house::shape::{Corner, Part, Skin};

    fn read<T: Copy + Default>(b: &Bound, off: usize) -> T {
        get(b.address() + off).unwrap()
    }

    #[test]
    fn a_bound_names_its_boxes_where_they_are() {
        let mut part = parts().into_iter().find(|p| !p.solids.is_empty()).unwrap();
        part.solids = vec![
            Solid { centre: [1.0, 2.0, 3.0], half: [2.0, 0.01, 1.0], turn: 0.0, tilt: 0.0 },
            Solid { centre: [0.0; 3], half: [2.0, 0.1, 1.0], turn: std::f32::consts::FRAC_PI_2, tilt: 0.0 },
        ];
        let blocks = Blocks::new(part).unwrap();
        let b = Bound::new(0x1000, &blocks).unwrap();
        assert_eq!(read::<usize>(&b, 0), 0x1000 + COMPOSITE_VTABLE);
        assert_eq!(read::<[u16; 2]>(&b, 0x98), [2, 2]);
        let list: usize = read(&b, 0x70);
        for i in 0..2 {
            let child: usize = get(list + 8 * i).unwrap();
            assert_eq!(get::<usize>(child), Some(0x1000 + BOX_VTABLE));
            assert_eq!(child % 16, 0);
        }
        assert_eq!(get::<[f32; 3]>(get::<usize>(list).unwrap() + 0x20), Some([2.0, HALF_LEAST, 1.0]), "never thinner than the title takes");
        let m: [[f32; 4]; 2] = get(read::<usize>(&b, 0x78) + 0x40).unwrap();
        assert!((m[0][1] - 1.0).abs() < 1e-6 && (m[1][0] + 1.0).abs() < 1e-6, "a quarter turn to the left: {m:?}");
        let (hi, lo): ([f32; 3], [f32; 3]) = (read(&b, 0x20), read(&b, 0x30));
        assert!((0..3).all(|a| lo[a] <= blocks.low[a] && hi[a] >= blocks.high[a]));
        assert!(hi[2] >= 4.0 && hi[1] >= 2.03);
        assert!(b.unused());
    }

    #[test]
    fn a_ramp_goes_up_the_way_it_is_turned() {
        let mut part = parts().into_iter().find(|p| !p.solids.is_empty()).unwrap();
        let (turn, tilt) = (std::f32::consts::FRAC_PI_2, 0.6f32);
        part.solids = vec![Solid { centre: [0.0, 0.0, 40.0], half: [2.0, 0.5, 0.1], turn, tilt }];
        let b = Bound::new(0x1000, &Blocks::new(part).unwrap()).unwrap();
        let m: [[f32; 4]; 4] = get(read::<usize>(&b, 0x78)).unwrap();
        let near = |a: [f32; 4], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6);
        assert!(near(m[0], [0.0, tilt.cos(), tilt.sin()]) && near(m[1], [-1.0, 0.0, 0.0]) && near(m[2], [0.0, -tilt.sin(), tilt.cos()]), "{m:?}");
        let high: [f32; 3] = read(&b, 0x20);
        assert!((high[2] - (40.0 + 2.0 * tilt.sin() + 0.1 * tilt.cos())).abs() < 1e-4, "its bound holds its raised end: {high:?}");
    }

    #[test]
    fn a_bound_still_used_is_not_freed() {
        let blocks = Blocks::new(parts().into_iter().find(|p| !p.solids.is_empty()).unwrap()).unwrap();
        let mut b = Bound::new(0x1000, &blocks).unwrap();
        // SAFETY: the bound's own count, ours alone here.
        unsafe { ((b.address() + 0x3C) as *mut i32).write(USED + 1) };
        assert!(!b.unused());
        unsafe { ((b.address() + 0x3C) as *mut i32).write(USED) };
        let physics = [0usize, 0, 0, 0, b.address()];
        b.archetype = physics.as_ptr() as usize;
        assert!(!b.unused(), "the physics it is on still has it");
        b.archetype = 0;
        assert!(b.unused());
    }

    #[test]
    fn none_or_too_many_boxes_make_no_bound() {
        let c = |x: f32| Corner { at: [x, x * x, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.0; 2] };
        let s = Solid { centre: [0.0; 3], half: [1.0; 3], turn: 0.0, tilt: 0.0 };
        for n in [0, MOST + 1] {
            let part = Part { skin: Skin::Black, corners: vec![c(0.0), c(1.0), c(2.0)], faces: vec![[0, 1, 2]], solids: vec![s; n] };
            assert!(Bound::new(0x1000, &Blocks::new(part).unwrap()).is_none());
        }
    }
}
