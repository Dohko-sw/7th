//! A picture of ours on a model of ours: a texture made by the title's own factory, its view put in
//! the slot of the model's own shader where the template's picture was. After FasterMP's
//! `pictures.rs` (GPL-3.0).
//!
//! One texture a finish, kept for the session: there are few, and what frees one is not needed.

use super::keys::TEMPLATE;
use super::mem::{Code, R, at, get, put, writable};
use crate::clothes::{Held, joaat};
use seventh_house::finish::Picture;

/// Fills a texture's description.
const FILL: Code = Code {
    name: "the texture description",
    rva: 0x501_F4A0,
    bytes: "56 53 44 0F B7 5C 24 50 8A 44 24 40 44 8A 54 24 58 8A 5C 24 38 40 8A 74 24 48",
};
/// The factory, and the jump the title reaches it by.
const STUB: Code = Code { name: "the jump to the texture factory", rva: 0x520_4E60, bytes: "E9 4B 70 14 FB" };
const FACTORY: Code =
    Code { name: "the texture factory", rva: 0x34_BEB0, bytes: "41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 68" };
pub(super) const SITES: [&Code; 3] = [&FILL, &STUB, &FACTORY];
const VIEW_VTABLE: usize = 0x61E_CDA0;
const TEXTURE_VTABLE: usize = 0x61E_CDB0;
const RGBA8_SRGB: u64 = 0x1D;
const NAMES: u64 = 0x5A5A_7E71_0000_0000;
/// In the drawable: its one shader, and that shader's pictures.
const SHADER: usize = 0x8B0;
const PICTURES: usize = 0x428;
const MOST: usize = 16;

pub(super) fn vtables_hold(base: usize, code: std::ops::Range<usize>) -> bool {
    [VIEW_VTABLE, TEXTURE_VTABLE].iter().all(|&v| get::<usize>(base + v).is_some_and(|f| code.contains(&f)))
}

#[repr(C, align(16))]
struct Aligned([u8; 64]);

/// A texture's view, there for the session.
pub(super) fn make(base: usize, n: usize, p: &Picture) -> R<usize> {
    if !p.side.is_power_of_two() || p.rgba.len() != p.side * p.side * 4 {
        return Err("a picture of an odd size".into());
    }
    let mut about = Aligned([0; 64]);
    let zero = Aligned([0; 64]);
    let data = [p.rgba.as_ptr() as u64, p.rgba.len() as u64, 0, 0, 0, 0];
    let (about, side) = (about.0.as_mut_ptr() as u64, p.side as u64);
    let _held = Held::take(base).ok_or("the title's lock is not there")?;
    // SAFETY: both compared, called with what FasterMP found they take, on a script thread; the
    // factory copies the pixels before it returns.
    let texture = unsafe {
        FILL.call(base, &[about, RGBA8_SRGB, side, side, 1, 0, 255, 1, 1]).ok_or("the description faulted")?;
        FACTORY
            .call(base, &[NAMES | n as u64, about, 0, 2, data.as_ptr() as u64, 8, 0, zero.0.as_ptr() as u64, 0, 0])
            .ok_or("the factory faulted")? as usize
    };
    if at::<usize>(texture)? != base + TEXTURE_VTABLE {
        return Err("the factory made something else".into());
    }
    let view: usize = at(texture + 0x28)?;
    if at::<usize>(view)? != base + VIEW_VTABLE || at::<usize>(view + 8)? != texture {
        return Err("the texture has no view of its own".into());
    }
    Ok(view)
}

/// A picture put on, and what was there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Worn {
    slot: usize,
    view: usize,
    was: usize,
}

impl Worn {
    pub(super) fn holds(&self) -> bool {
        get(self.slot) == Some(self.view)
    }

    /// The template's back, before the model goes: it then holds nothing of ours.
    pub(super) fn off(&self, base: usize) -> R<()> {
        let _held = Held::take(base).ok_or("the title's lock is not there")?;
        if self.holds() && !put(self.slot, self.was) {
            return Err("our picture could not be taken off".into());
        }
        Ok(())
    }
}

pub(super) fn wear(base: usize, drawable: usize, view: usize) -> R<Worn> {
    let _held = Held::take(base).ok_or("the title's lock is not there")?;
    let slot = diffuse(drawable)?;
    let was: usize = at(slot)?;
    // The template's is a tagged reference of the streamer's.
    if was >> 63 == 0 && get::<usize>(was) != Some(base + VIEW_VTABLE) {
        return Err("something else is where the picture goes".into());
    }
    if !writable(slot, 8, false) || !put(slot, view) {
        return Err("the place of the picture cannot be written".into());
    }
    Ok(Worn { slot, view, was })
}

/// Where the shader keeps its main picture, when all of it lies in the model's own memory.
fn diffuse(drawable: usize) -> R<usize> {
    let group: usize = at(drawable + 0x10)?;
    if at::<u16>(group + 0x18)? != 1 {
        return Err("the template has more than one shader".into());
    }
    let shader: usize = at(at::<usize>(group + 0x10)?)?;
    let list: usize = at(shader + 0x10)?;
    if shader != drawable + SHADER || list != drawable + PICTURES {
        return Err("the shader is not the model's own".into());
    }
    // The effect's instance, its definition: that one starts with its counts, not with a pointer.
    let def: usize = at(at::<usize>(shader)?)?;
    let head: [u8; 8] = at(def)?;
    let n = usize::from(head[1]);
    if head[0] != 1 || !(1..=MOST).contains(&n) || usize::from(head[4]) <= n || PICTURES + 8 * (n + 1) > SHADER || at::<usize>(list + 8 * n)? != 0 {
        return Err("the shader's pictures are not listed as expected".into());
    }
    let rows: usize = at(def + 0x50)?;
    let mut found = None;
    for i in 0..=n {
        let row: [u32; 4] = at(rows + 16 * i)?;
        if row[2] & 0xFFFF != if i == n { 0 } else { i as u32 } {
            return Err("the shader's pictures are numbered otherwise".into());
        }
        if i < n && row[0] == joaat("", "diffusetex") && found.replace(i).is_some() {
            return Err("the shader has two main pictures".into());
        }
    }
    found.map(|i| list + 8 * i).ok_or_else(|| format!("no main picture in the shader of {TEMPLATE:016x}"))
}

/// The way to the picture, address by address with the words there: for the log, when it is not as
/// expected.
pub(super) fn way(drawable: usize) -> String {
    let mut out = String::new();
    let mut step = |name: &str, from: usize, n: usize| {
        let words: Vec<String> = (0..n).map(|i| get::<u64>(from + 8 * i).map_or("?".into(), |v| format!("{v:x}"))).collect();
        out += &format!("; {name} {from:#x}: {}", words.join(" "));
        from
    };
    let next = |a: usize| get::<usize>(a).unwrap_or(0);
    let group = step("group", next(drawable + 0x10), 4);
    step("shaders", next(group + 0x10), 2);
    let shader = step("shader", drawable + SHADER, 4);
    step("pictures", next(shader + 0x10), 8);
    let fx = step("effect", next(shader), 2);
    let def = step("definition", next(fx), 12);
    step("rows", next(def + 0x50), 12);
    out
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// A drawable with the template's shader as the title lays it out. The counts are those the
    /// game had on 2026-12-28.
    struct Laid {
        drawable: Vec<u64>,
        _rest: [Vec<u64>; 5],
    }

    fn laid(counts: u64, main: usize) -> Laid {
        let to = |v: &Vec<u64>| v.as_ptr() as u64;
        let mut rows = vec![0u64; 12];
        for i in 0..5u64 {
            rows[2 * i as usize] = if i as usize == main { u64::from(joaat("", "diffusetex")) } else { 0x1234 + i };
            rows[2 * i as usize + 1] = i;
        }
        let mut def = vec![0u64; 12];
        (def[0], def[10]) = (counts, to(&rows));
        let fx = vec![to(&def), 0];
        let mut drawable = vec![0u64; 0x8D0 / 8];
        let shader = to(&drawable) + SHADER as u64;
        let shaders = vec![shader];
        let group = vec![0, 0, to(&shaders), 1];
        drawable[2] = to(&group);
        drawable[SHADER / 8] = to(&fx);
        drawable[SHADER / 8 + 2] = to(&drawable) + PICTURES as u64;
        (0..5).for_each(|i| drawable[PICTURES / 8 + i] = 1 << 63 | i as u64);
        Laid { drawable, _rest: [rows, def, fx, shaders, group] }
    }

    const COUNTS: u64 = 0x00F0_0127_0000_0501;

    #[test]
    fn the_main_picture_is_found_by_the_effects_own_counts() {
        for main in [0, 3] {
            let l = laid(COUNTS, main);
            let at = l.drawable.as_ptr() as usize;
            assert_eq!(diffuse(at), Ok(at + PICTURES + 8 * main));
        }
    }

    #[test]
    fn another_layout_is_refused_and_said_word_by_word() {
        for counts in [COUNTS - 1, 0x0000_0127_0000_0001, 0x0000_0001_0000_0501, 0x0000_0127_0000_1101] {
            let l = laid(counts, 0);
            assert!(diffuse(l.drawable.as_ptr() as usize).is_err(), "{counts:x}");
        }
        assert!(diffuse(laid(COUNTS, 9).drawable.as_ptr() as usize).unwrap_err().contains("no main picture"));
        assert!(way(laid(COUNTS, 0).drawable.as_ptr() as usize).contains("f0012700000501"));
        assert!(way(0).contains('?'));
    }
}
