//! The boxes of a loaded model of ours made to hold what it draws (the title hides a model by
//! them), and how far it is drawn. Offsets from FasterMP's `bounds.rs` and `switch.rs` (GPL-3.0).

use super::blocks::Blocks;
use super::mem::{R, at, get, put, writable};

/// Metres, copied by an object as it is made; the template's is that of a small prop.
const DRAWN_TO: f32 = 400.0;

/// Makes the box at `b` (lowest at +0, highest at +0x10) hold ours, or be it. `false`: not a box,
/// or not writable.
pub(super) fn hold(b: usize, low: [f32; 3], high: [f32; 3], exact: bool) -> bool {
    let (Some(lo), Some(hi)) = (get::<[f32; 3]>(b), get::<[f32; 3]>(b + 0x10)) else { return false };
    if !writable(b, 0x1C, false) {
        return false;
    }
    if exact {
        return put(b, low) && put(b + 0x10, high);
    }
    if (0..3).any(|a| !lo[a].is_finite() || !hi[a].is_finite() || lo[a] > hi[a]) {
        return false;
    }
    let lo: [f32; 3] = std::array::from_fn(|a| lo[a].min(low[a]));
    let hi: [f32; 3] = std::array::from_fn(|a| hi[a].max(high[a]));
    put(b, lo) && put(b + 0x10, hi)
}

/// The sphere (centre, radius) kept before a box, around that box.
fn sphere(b: usize) -> bool {
    let (Some(lo), Some(hi)) = (get::<[f32; 3]>(b), get::<[f32; 3]>(b + 0x10)) else { return false };
    let c: [f32; 3] = std::array::from_fn(|a| (lo[a] + hi[a]) / 2.0);
    let r = (0..3).map(|a| (hi[a] - lo[a]).powi(2)).sum::<f32>().sqrt() / 2.0;
    r.is_finite() && put(b - 0x10, [c[0], c[1], c[2], r])
}

/// The one model of a drawable's finest level, and the buffer of its one part's corners.
pub(super) fn corners_of(drawable: usize) -> R<(usize, usize)> {
    let level: usize = at(drawable + 0x50)?;
    let (models, count): (usize, u16) = (at(level)?, at(level + 8)?);
    if count != 1 {
        return Err(format!("the template has {count} models, not one"));
    }
    let model: usize = at(models)?;
    let parts: u16 = at(model + 0x36)?;
    if parts != 1 {
        return Err(format!("the template has {parts} parts, not one"));
    }
    Ok((model, at(at::<usize>(at(model + 8)?)? + 8)?))
}

/// Fits the model of `info`, loaded as `drawable`, no object of it in the world yet. `length`: that
/// of the corners it was given. What it says goes in the log once.
pub(super) fn fit(image: std::ops::Range<usize>, info: usize, drawable: usize, blocks: &Blocks, length: usize) -> R<String> {
    if at::<u8>(info + 0x84)? & 0xF != 0xA {
        return Err("our model is not a drawable of its own".into());
    }
    let levels: [usize; 4] = at(drawable + 0x50)?;
    let (model, buffer) = corners_of(drawable)?;
    let held = at::<u32>(buffer + 8)? as usize * usize::from(at::<u16>(buffer + 12)? & 0xFFF);
    if held != length {
        return Err(format!("the loaded model holds {held} bytes of corners, not our {length}"));
    }
    let (low, high) = (blocks.low, blocks.high);
    let own = !get::<usize>(buffer + 0x50).is_some_and(|v| image.contains(&v));
    if own && !hold(buffer + 0x50, low, high, false) {
        return Err("the box of the corners could not be written".into());
    }
    match get::<usize>(model + 0x18).filter(|&p| p != 0) {
        Some(b) if !hold(b, low, high, false) => return Err("the box of the part could not be written".into()),
        None if !own => return Err("the part has no box".into()),
        _ => {}
    }
    for (what, b, exact) in [("drawable", drawable + 0x30, false), ("model info", info + 0x30, true)] {
        if !hold(b, low, high, exact) || !sphere(b) {
            return Err(format!("the box of the {what} could not be written"));
        }
    }
    let far: f32 = at(info + 0x3C)?;
    if far < DRAWN_TO && !put(info + 0x3C, DRAWN_TO) {
        return Err("how far it is drawn could not be written".into());
    }
    let switch: [f32; 4] = at(drawable + 0x70)?;
    let one = levels[1..].iter().all(|&l| l == 0);
    if one && switch[0].is_finite() && switch[0] < DRAWN_TO {
        let _ = put(drawable + 0x70, 9998f32);
    }
    Ok(format!("drawn to {far} m before, levels {:?} at {switch:?}", levels.map(|l| l != 0)))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::house::shapes::blocks::tests::parts;

    struct Loaded {
        memory: Vec<Vec<u64>>,
        info: usize,
        drawable: usize,
        buffer: usize,
    }

    impl Loaded {
        fn block(&mut self, words: usize) -> usize {
            self.memory.push(vec![0; words]);
            self.memory.last().unwrap().as_ptr() as usize
        }
    }

    fn loaded(length: u32) -> Loaded {
        let mut l = Loaded { memory: Vec::new(), info: 0, drawable: 0, buffer: 0 };
        (l.info, l.drawable, l.buffer) = (l.block(0x20), l.block(0x20), l.block(0x20));
        let (list, models, model, slots, part) = (l.block(2), l.block(1), l.block(8), l.block(1), l.block(2));
        assert!(put(l.info + 0x84, 0xAu8) && put(l.info + 0x3C, 60f32));
        assert!(put(l.drawable + 0x50, list) && put(list, models) && put(list + 8, 1u16) && put(models, model));
        assert!(put(model + 8, slots) && put(model + 0x36, 1u16) && put(slots, part) && put(part + 8, l.buffer));
        assert!(put(l.buffer + 8, length / 4) && put(l.buffer + 12, 4u16));
        l
    }

    #[test]
    fn every_box_holds_the_part_and_a_second_shape_does_not_keep_the_firsts() {
        let blocks = Blocks::new(parts().remove(0)).unwrap();
        let l = loaded(4000);
        fit(1..2, l.info, l.drawable, &blocks, 4000).unwrap();
        for b in [l.buffer + 0x50, l.drawable + 0x30, l.info + 0x30] {
            let (lo, hi) = (get::<[f32; 3]>(b).unwrap(), get::<[f32; 3]>(b + 0x10).unwrap());
            assert!((0..3).all(|a| lo[a] <= blocks.low[a] && hi[a] >= blocks.high[a]));
        }
        assert_eq!(get::<f32>(l.info + 0x3C), Some(DRAWN_TO));
        assert!(get::<f32>(l.info + 0x2C).unwrap() > 1.0, "its sphere");
        assert!(put(l.info + 0x30, [-900f32; 3]));
        fit(1..2, l.info, l.drawable, &blocks, 4000).unwrap();
        assert_eq!(get::<[f32; 3]>(l.info + 0x30), Some(blocks.low));
    }

    #[test]
    fn a_model_that_holds_another_shape_is_refused() {
        let blocks = Blocks::new(parts().remove(0)).unwrap();
        let l = loaded(4000);
        assert!(fit(1..2, l.info, l.drawable, &blocks, 4016).unwrap_err().contains("4016"));
        assert!(put(l.info + 0x84, 1u8));
        assert!(fit(1..2, l.info, l.drawable, &blocks, 4000).is_err());
        assert!(fit(1..2, 0, 0, &blocks, 4000).is_err());
    }
}
