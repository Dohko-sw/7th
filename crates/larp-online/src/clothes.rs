//! What a ped wears, read and changed through the title's own functions: the pieces it is drawn
//! with, one more put on, whole categories taken off, the looks its model has. No script command
//! gives this. Build 1.0.2.1 only, every function compared byte for byte first; a function that
//! faults turns it all off for good: people then keep the clothes they came in.
//!
//! Addresses and methods: FasterMP (GPL-3.0, `mods/sixm/src/outfit*.rs`, parts by TideOPL), the
//! removal by category from Kerosene's MetaPed research (MIT, ACDevkit), the list of a model's
//! looks from ViceLink (GPL-3.0). See CREDITS.md.

use std::sync::atomic::{AtomicBool, Ordering};

use larp_weather::game::read;

use crate::engine::{Site, guarded, same};
use crate::natives::Entity;

const LOCK: usize = 0x4B40;
const UNLOCK: usize = 0x4D9_DAB0;
/// The lock the script commands on peds run under (counted: a thread may hold it twice).
const NATIVE_LOCK: usize = 0xAAD_44E0;
/// `(address of a handle)` -> the ped
const PED_OBJECT: usize = 0x526_E340;
/// `(out 12 bytes, item, context, state)`
const DESCRIBE: usize = 0x1A6_7930;
/// `(out, ped, 1, description, 0, list)`
const PUT_ON: usize = 0x279_7AE0;
/// `(model, 0, 0)` -> what the title knows of it
const LOOKUP: usize = 0xB_F810;
/// `(out 12 bytes, model, look)`
const BUILD: usize = 0x279_46F0;
/// `(context, item)` -> its entry, or 0
const PIECE_ENTRY: usize = 0x6_5FB0;
const PIECE_ENTRY_2: usize = 0x3E4_79A0;
/// `(entity id)` -> what the ped is drawn from
const APPEARANCE: usize = 0x50A_16E0;
/// `(model data)` -> 0 or 1
const CONTEXT: usize = 0x279_9490;
/// `(context, item, state)` -> bool
const VALID: usize = 0x3E4_7940;
/// `(ped, categories, 0, flags)`
const REMOVE: usize = 0x27A_B720;
const REMOVE_FLAGS: u64 = 0x1D;
/// `(ped, collection)` -> bool: a collection of pieces becomes the ped's own
const ATTACH: usize = 0x1AD_8A60;
/// `(collection, 1, built, failed)` -> bool: the look made whole, then given to `built`
const BUILD_LOOK: usize = 0x279_93D0;
/// What the title itself does with a look it built, or could not, and how it copies what each is
/// told (20 and 4 bytes); nothing to undo.
const BUILT: usize = 0x384_FD20;
const COPY_20: usize = 0x2FA_9450;
const FAILED: usize = 0x279_9220;
const COPY_4: usize = 0x13B_41F0;
const NOTHING: usize = 0x4380;
/// The title's list of peds, and an instruction that reads it.
const PEDS: usize = 0xABB_6918;
const PEDS_USE: usize = 0x7_7C55;
/// The looks of every model: an open-addressing table.
const LOOKS: usize = 0x78A_9640;

const SITES: [Site; 13] = [
    Site { name: "LOCK", rva: LOCK, bytes: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28] },
    Site { name: "UNLOCK", rva: UNLOCK, bytes: &[0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A] },
    Site { name: "PED_OBJECT", rva: PED_OBJECT, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F] },
    Site { name: "DESCRIBE", rva: DESCRIBE, bytes: &[0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28] },
    Site { name: "PUT_ON", rva: PUT_ON, bytes: &[0x56, 0x57, 0x48, 0x81, 0xEC, 0x98, 0, 0] },
    Site { name: "LOOKUP", rva: LOOKUP, bytes: &[0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xC9, 0x74] },
    Site { name: "BUILD", rva: BUILD, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE] },
    Site { name: "PIECE_ENTRY", rva: PIECE_ENTRY, bytes: &[0x0F, 0xB6, 0xC1, 0x48, 0x8D, 0x0C, 0x40, 0xC1] },
    Site { name: "PIECE_ENTRY_2", rva: PIECE_ENTRY_2, bytes: &[0x0F, 0xB6, 0xC1, 0x48, 0x8D, 0x0C, 0x40, 0xC1] },
    Site { name: "APPEARANCE", rva: APPEARANCE, bytes: &[0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D] },
    Site { name: "CONTEXT", rva: CONTEXT, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x31, 0xD2, 0x45] },
    Site { name: "VALID", rva: VALID, bytes: &[0x56, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x44, 0x89] },
    Site {
        name: "REMOVE",
        rva: REMOVE,
        bytes: &[
            0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x85, 0xC9, 0x74, 0x48, 0x83, 0x7A, 0x08, 0, 0x48,
            0x89, 0xD7, 0x74, 0x3F, 0x8B, 0xA9, 0x9C, 0, 0, 0,
        ],
    },
];

/// What making a look again as a whole takes (Kerosene, MIT: `metaped.cpp`). Not found: only that
/// is off.
const WHOLE_SITES: [Site; 8] = [
    Site { name: "ATTACH", rva: ATTACH, bytes: &[0x41, 0xB0, 0x02, 0xE9, 0xA8, 0x03, 0, 0] },
    Site { name: "BUILD_LOOK", rva: BUILD_LOOK, bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x98, 0, 0, 0, 0x89, 0xCE] },
    Site { name: "BUILT", rva: BUILT, bytes: &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x78, 0x44, 0x8B, 0x01, 0x49, 0x81, 0xF8, 0xFF, 0xFF, 0x01, 0] },
    Site { name: "COPY_20", rva: COPY_20, bytes: &[0x48, 0x85, 0xC9, 0x74, 0x0E, 0x8B, 0x02, 0x89, 0x01] },
    Site { name: "FAILED", rva: FAILED, bytes: &[0x8B, 0x09, 0xE9, 0x99, 0x92, 0xFD, 0xFF] },
    Site { name: "COPY_4", rva: COPY_4, bytes: &[0x48, 0x85, 0xC9, 0x74, 0x04, 0x8B, 0x02, 0x89, 0x01, 0xC3] },
    Site { name: "NOTHING", rva: NOTHING, bytes: &[0xC3, 0xCC, 0xCC, 0xCC] },
    Site {
        name: "PEDS_USE",
        rva: PEDS_USE,
        bytes: &[0x4C, 0x8B, 0x05, 0xBC, 0xEC, 0xB3, 0x0A, 0x44, 0x89, 0xCA, 0x81, 0xE2, 0xFF, 0xFF, 0x01, 0, 0x4D, 0x8B, 0x50, 0x28],
    },
];

/// Something the title calls when a look is built: it copies what `told` points at.
#[repr(C)]
struct Told {
    told: *const u32,
    call: usize,
    copy: usize,
    drop: usize,
}

/// A piece's first state.
const BASE_STATE: u32 = 0x44E2_1C90;
/// The most pieces a person is drawn from (43 blocks of three).
const MOST_DRAWN: usize = 129;
const MOST_LOOKS: u32 = 128;
const MOST_STATES: usize = 64;

/// How the game names its categories.
pub const fn joaat(prefix: &str, name: &str) -> u32 {
    let (p, n) = (prefix.as_bytes(), name.as_bytes());
    let mut h: u32 = 0;
    let mut i = 0;
    while i < p.len() + n.len() {
        h = h.wrapping_add(if i < p.len() { p[i] } else { n[i - p.len()] } as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The body under the clothes, in the two ways models have it.
const BODY: [[u32; 2]; 2] =
    [[joaat("", "basetops"), joaat("", "basebottoms")], [joaat("", "bodyuppers"), joaat("", "bodylowers")]];

/// A piece a ped is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub item: u32,
    pub category: u32,
    pub state: u32,
}

pub fn is_body(category: u32) -> bool {
    BODY.iter().flatten().any(|&c| c == category)
}

/// Whether clothes may come off someone drawn like this: there is a body under them.
pub fn has_body(drawn: &[Drawn]) -> bool {
    let has = |c: u32| drawn.iter().any(|d| d.category == c);
    BODY.iter().any(|[up, down]| has(*up) && has(*down))
}

pub struct Clothes {
    base: usize,
    on: AtomicBool,
    /// [`WHOLE_SITES`] are all there.
    whole: bool,
}

/// A lock of the title's, let go when dropped: where the title is, and the lock.
pub(crate) struct Held(usize, usize);

/// Whether the title's function is there: its own code, or the engine's faster lock put in its
/// place after the start (`LARP_TTAS_SPINFIX`: a jump over the entry, traps over the rest of it) or,
/// in the converted game, by the conversion. That one takes the same lock.
fn has_site(base: usize, s: &Site) -> bool {
    let at = base + s.rva;
    same(at, s.bytes)
        || (s.rva == LOCK && same(at, &[0xE9]) && (5..s.bytes.len()).all(|i| read::<u8>(at + i) == Some(0xCC)))
        || (s.rva == LOCK && crate::engine::taken_over(base, s.rva, s.bytes))
}

impl Held {
    /// `None`: `LOCK` or `UNLOCK` is not what it should be, or it faulted.
    pub(crate) fn take(base: usize) -> Option<Held> {
        Held::of(base, base + NATIVE_LOCK)
    }

    /// The same for another lock of that kind, at `lock`.
    pub(crate) fn of(base: usize, lock: usize) -> Option<Held> {
        if !SITES[..2].iter().all(|s| has_site(base, s)) {
            return None;
        }
        guarded(base, LOCK, &[lock as u64])?;
        Some(Held(base, lock))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = guarded(self.0, UNLOCK, &[self.1 as u64]);
    }
}

impl Clothes {
    pub fn at(base: usize) -> Clothes {
        let bad = SITES.iter().find(|s| !has_site(base, s));
        if let Some(s) = bad {
            tracing::warn!("online: {} is not what build 1.0.2.1 has there: clothes off", s.name);
        }
        let gone = WHOLE_SITES.iter().find(|s| !has_site(base, s));
        if let (None, Some(s)) = (bad, gone) {
            tracing::warn!("online: {} is not what build 1.0.2.1 has there: hair keeps its colour", s.name);
        }
        Clothes { base, on: AtomicBool::new(bad.is_none()), whole: gone.is_none() }
    }

    pub fn available(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    fn call(&self, rva: usize, args: &[u64]) -> Option<u64> {
        let r = guarded(self.base, rva, args);
        if r.is_none() && self.on.swap(false, Ordering::Relaxed) {
            tracing::warn!("online: clothes off for good after that fault");
        }
        r
    }

    fn locked<R>(&self, f: impl FnOnce() -> Option<R>) -> Option<R> {
        if !self.available() {
            return None;
        }
        self.call(LOCK, &[(self.base + NATIVE_LOCK) as u64])?;
        let _held = Held(self.base, self.base + NATIVE_LOCK);
        f()
    }

    /// `f` on the ped's object and its body context, all under one hold of the lock.
    fn ped<R>(&self, ped: Entity, f: impl FnOnce(usize, u64) -> Option<R>) -> Option<R> {
        self.locked(|| {
            let object = self.call(PED_OBJECT, &[(&raw const ped) as u64])? as usize;
            read::<[u64; 20]>(object)?;
            let model = read::<usize>(object + 0x20).filter(|&p| p != 0)?;
            let data = read::<usize>(model + 0x60).filter(|&p| p != 0)?;
            let context = self.call(CONTEXT, &[data as u64])? as u32;
            if context > 1 { None } else { f(object, context as u64) }
        })
    }

    /// What the ped creation takes to make `model` in one of its looks.
    pub fn descriptor(&self, model: u64, look: u32) -> Option<[u32; 3]> {
        if model == 0 || look == 0 {
            return None;
        }
        self.locked(|| {
            let info = self.call(LOOKUP, &[model, 0, 0])? as usize;
            if read::<u8>(info.wrapping_add(0x99))? & 7 != 6 || read::<u64>(info.wrapping_add(0x60))? != model {
                return None;
            }
            let mut d = [0u32; 4];
            self.call(BUILD, &[d.as_mut_ptr() as u64, model, look as u64])?;
            (d[0] == look && d[2] & 0xF == 4 && d[2] & 0x100 == 0).then_some([d[0], d[1], d[2]])
        })
    }

    /// Every look of the ped's model.
    pub fn looks(&self, ped: Entity) -> Vec<u32> {
        let find = |object: usize| {
            let key = read::<u32>(read::<usize>(object + 0x20)?.wrapping_add(0x21C)).filter(|&k| k != 0)?;
            let store = read::<usize>(self.base + LOOKS)?;
            let (size, table) = (read::<u32>(store)?, read::<usize>(store.wrapping_add(8))?);
            if !size.is_power_of_two() || size > 65_536 {
                return None;
            }
            for i in 0..size.min(4096) {
                let entry = table.wrapping_add((key.wrapping_add(i) & (size - 1)) as usize * 0x18);
                match read::<u32>(entry)? {
                    0 => return None,
                    k if k == key => {
                        let (count, list) = (read::<u32>(entry + 0xC)?, read::<usize>(entry + 0x10)?);
                        let mut out: Vec<u32> = Vec::new();
                        for n in 0..count.min(MOST_LOOKS) as usize {
                            match read::<u32>(list.wrapping_add(n * 0x20)) {
                                Some(look) if look != 0 && !out.contains(&look) => out.push(look),
                                Some(_) => {}
                                None => break,
                            }
                        }
                        return Some(out);
                    }
                    _ => {}
                }
            }
            None
        };
        self.ped(ped, |object, _| find(object)).unwrap_or_default()
    }

    fn appearance(&self, object: usize) -> Option<usize> {
        let id = read::<u32>(object + 0x9C)?;
        self.call(APPEARANCE, &[id as u64]).map(|a| a as usize).filter(|&a| a != 0)
    }

    /// The look the ped was made in.
    pub fn look_of(&self, ped: Entity) -> Option<u32> {
        self.ped(ped, |object, _| {
            let at = self.appearance(object)?;
            let count = read::<u32>(at + 0x154)?;
            let record = read::<usize>(read::<usize>(at + 0x158)?).filter(|_| (1..=512).contains(&count))?;
            let d = read::<[u32; 3]>(record.wrapping_add(0x3E0))?;
            (d[0] != 0 && d[2] & 0xF == 4 && d[2] & 0x100 == 0).then_some(d[0])
        })
    }

    fn drawn_of(&self, object: usize) -> Option<Vec<Drawn>> {
        let at = self.appearance(object)?;
        let count = read::<u32>(at + 0x160)? as usize;
        if count > MOST_DRAWN {
            return None;
        }
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let block = read::<usize>(at + 0x168 + 8 * (i / 3)).filter(|&b| b != 0)?;
            let record = read::<usize>(block + 40 * (i % 3))?;
            if record != 0 {
                let [item, category] = read::<[u32; 2]>(record + 0x50)?;
                out.push(Drawn { item, category, state: read::<u32>(record + 0x3C)? });
            }
        }
        // Worn without a piece of its own to draw (a hair colour, say): no category, no state.
        let more = read::<u32>(at + 0x2C4)? as usize;
        if more != 0 && more <= MOST_DRAWN {
            let list = read::<usize>(at + 0x2C8).filter(|&l| l != 0)?;
            for i in 0..more {
                let record = read::<usize>(list + 8 * i)?;
                let item = if record == 0 { 0 } else { read::<u32>(record)? };
                if item != 0 && !out.iter().any(|d| d.item == item) {
                    out.push(Drawn { item, category: 0, state: 0 });
                }
            }
        }
        Some(out)
    }

    /// What the ped is drawn with now; `None` while it cannot be read (it is still coming in).
    pub fn drawn(&self, ped: Entity) -> Option<Vec<Drawn>> {
        self.ped(ped, |object, _| self.drawn_of(object)).filter(|d| !d.is_empty())
    }

    /// The states (colours) a piece comes in, its own and those of the pieces it is made from.
    pub fn states(&self, item: u32) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        let _ = self.locked(|| {
            let mut at = item;
            for _ in 0..8 {
                let entry = self.call(PIECE_ENTRY, &[0, at as u64])? as usize;
                if at == 0 || entry == 0 {
                    break;
                }
                let count = read::<i32>(entry + 0xC)?.clamp(0, 256) as usize;
                let states = read::<usize>(entry + 0x10)?;
                for i in 0..count {
                    let state = read::<u32>(states.wrapping_add(0xB8 * i))?;
                    if state != 0 && !out.contains(&state) && out.len() < MOST_STATES {
                        out.push(state);
                    }
                }
                at = read::<u32>(entry + 4)?;
            }
            Some(())
        });
        out
    }

    /// Asks for a piece on the ped, in a state (0: its first). `false`: the title knows no such
    /// piece for this body. It comes some frames later, if it does: [`Clothes::drawn`] tells.
    pub fn put_on(&self, ped: Entity, item: u32, state: u32) -> bool {
        self.ped(ped, |object, context| {
            let known = self.call(PIECE_ENTRY_2, &[context, item as u64])? != 0
                || self.call(PIECE_ENTRY, &[context, item as u64])? != 0;
            if item == 0 || !known {
                return None;
            }
            let wanted = if state == 0 { BASE_STATE } else { state };
            let valid = self.call(VALID, &[context, item as u64, wanted as u64])? & 0xFF != 0;
            if !valid && state != 0 {
                return None;
            }
            let (context, wanted) = if valid { (context, wanted) } else { (0, 0) };
            let mut d = [0u32; 4];
            self.call(DESCRIBE, &[d.as_mut_ptr() as u64, item as u64, context, wanted as u64])?;
            if d[0] != item || (valid && (d[1] != wanted || d[2] as u8 != ((context as u8) << 4 | 1))) {
                return None;
            }
            d[2] = d[2] & 0xFF00_FFFF | 0x000F_0000;
            let (mut out, list) = ([0u32; 4], [0u64; 4]);
            self.call(PUT_ON, &[out.as_mut_ptr() as u64, object as u64, 1, d.as_ptr() as u64, 0, list.as_ptr() as u64])
        })
        .is_some()
    }

    pub fn may_build(&self) -> bool {
        self.whole && self.available()
    }

    /// Makes the ped's look again as a whole from `collection`, which holds what it wears: the
    /// title's own steps (Kerosene, MIT). Putting a piece on changes that piece alone; what one
    /// says of another (the hair's colour, the body under clothes) only shows after this. It lands
    /// some frames later, and the title keeps the collection. `None`: it would not.
    pub fn build(&self, ped: Entity, collection: u32) -> Option<()> {
        if !self.may_build() {
            return None;
        }
        self.ped(ped, |object, _| {
            let peds = read::<usize>(self.base + PEDS).filter(|&p| p != 0)?;
            let (first, size) = (read::<usize>(peds)?, read::<u32>(peds + 8)? as usize);
            let marks = read::<usize>(peds + 0x28).filter(|&m| m != 0)?;
            if size == 0 || first == 0 || object < first {
                return None;
            }
            let at = (object - first) / size & 0x1_FFFF;
            let handle = read::<u32>(marks + at * 4)? & 0xFFFE_0000 | at as u32;
            if self.call(ATTACH, &[object as u64, collection as u64])? & 0xFF == 0 {
                return None;
            }
            let to = |rva: usize| self.base + rva;
            let (whom, which) = ([handle, collection, 0, 0, 0], [collection]);
            let built = Told { told: whom.as_ptr(), call: to(BUILT), copy: to(COPY_20), drop: to(NOTHING) };
            let failed = Told { told: which.as_ptr(), call: to(FAILED), copy: to(COPY_4), drop: to(NOTHING) };
            let args = [collection as u64, 1, (&raw const built) as u64, (&raw const failed) as u64];
            (self.call(BUILD_LOOK, &args)? & 0xFF != 0).then_some(())
        })
    }

    /// Takes off everything the ped wears of these categories. `clothes`: only from someone with a
    /// body under them (for others the clothes are the body).
    pub fn take_off(&self, ped: Entity, categories: &[u32], clothes: bool) -> bool {
        #[repr(C)]
        struct List {
            at: *const u32,
            count: u32,
            zero: u32,
        }
        self.ped(ped, |object, _| {
            let drawn = self.drawn_of(object)?;
            let mut off: Vec<u32> = drawn.iter().map(|d| d.category).filter(|c| categories.contains(c)).collect();
            off.sort_unstable();
            off.dedup();
            if off.is_empty() {
                return Some(());
            }
            if clothes && !has_body(&drawn) {
                return None;
            }
            let list = List { at: off.as_ptr(), count: off.len() as u32, zero: 0 };
            self.call(REMOVE, &[object as u64, (&raw const list) as u64, 0, REMOVE_FLAGS]).map(drop)
        })
        .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_is_known_with_the_engines_faster_one_in_its_place() {
        let mut image = vec![0u8; LOCK + 64];
        let site = &SITES[0];
        assert_eq!(site.rva, LOCK);
        let mut with = |entry: &[u8]| {
            image[LOCK..LOCK + entry.len()].copy_from_slice(entry);
            has_site(image.as_ptr() as usize, site)
        };
        assert!(with(site.bytes));
        let mut jump = [0xCC; 12];
        jump[..5].copy_from_slice(&[0xE9, 1, 2, 3, 4]);
        assert_eq!(jump.len(), site.bytes.len());
        assert!(with(&jump));
        jump[11] = 0x90;
        assert!(!with(&jump), "somebody else's jump");
        assert!(!with(&[0; 12]));
        let mut other = vec![0u8; SITES[1].rva + 64];
        other[SITES[1].rva..SITES[1].rva + 5].copy_from_slice(&[0xE9, 0xCC, 0xCC, 0xCC, 0xCC]);
        assert!(!has_site(other.as_ptr() as usize, &SITES[1]), "only the lock is replaced");
    }

    #[test]
    fn categories_are_named_as_the_game_hashes_them() {
        assert_eq!(joaat("", "jackets"), 0xB82D_0DBA);
        assert_eq!(joaat("", "hair"), 0x864B_03AE);
        assert_eq!(joaat("", "base"), BASE_STATE);
        assert_eq!(joaat("alt", "pants"), joaat("", "altpants"));
    }

    #[test]
    fn clothes_come_off_only_when_there_is_a_body_under_them() {
        let d = |category| Drawn { item: 1, category, state: 0 };
        let [up, down] = BODY[1];
        assert!(has_body(&[d(up), d(5), d(down)]));
        assert!(!has_body(&[d(up), d(5)]) && !has_body(&[d(up), d(BODY[0][1])]));
    }

    #[test]
    fn another_build_dresses_nobody() {
        let image = vec![0u8; PED_OBJECT + 0x100];
        let c = Clothes::at(image.as_ptr() as usize);
        assert!(!c.available() && !c.put_on([1, 2], 3, 0) && !c.take_off([1, 2], &[3], false));
        assert!(c.looks([1, 2]).is_empty() && c.drawn([1, 2]).is_none() && c.states(3).is_empty());
        assert_eq!(c.descriptor(1, 2), None);
    }
}
