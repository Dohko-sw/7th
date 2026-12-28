//! Models under keys of our own, known to the title as its own models are: a copy of a template's
//! model info under a key no model has, with a drawable slot of its own that streams the
//! template's file. After FasterMP's `keys.rs` (GPL-3.0), which found the title's tables and the
//! order to fill them in, live.
//!
//! A key made stays for the session. FasterMP gives its keys back to the title, the riskiest part
//! of it; here a few keys are enough, since a key whose model is let go takes another shape at its
//! next load. So the title's stores never lose more than [`super::hook::CELLS`] slots.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::mem::{Bits, Code, R, at, get, may_write, set};
use crate::clothes::Held;

/// A prop of one part, whose corners have the picture's planes.
pub(crate) const TEMPLATE: u64 = 0x441B_6C55_5B26_8EE6;

/// Ours: no key of the title's has these top bits.
pub(super) fn key(n: usize) -> u64 {
    0x5A5A_7E70_0000_0001 + n as u64
}

/// `(key, &tagged, mode) -> info`
const LOOKUP: Code = Code { name: "the model lookup", rva: 0xB_F810, bytes: "56 57 55 53 48 85 C9 74 4B 44 8B 15" };
/// `(&module, &tagged, _, key)`: a cell of the model table.
const RESERVE: Code = Code { name: "the model table's reserve", rva: 0x267_7550, bytes: "41 57 41 56 41 54 56 57 53 48 83 EC" };
/// `(_, def) -> info`: a model info of the def's type, from the title's pool.
const INFO_NEW: Code = Code { name: "the model info maker", rva: 0x524_8D70, bytes: "56 48 83 EC 20 48 8B 02 48 8D 0D" };
/// `(store, &tagged, _, name)`: a slot of the drawable store, its vtable's +0xE0.
const ALLOCATE: Code = Code { name: "the drawable store's allocate", rva: 0x63_9710, bytes: "41 56 56 57 53 48 83 EC 28 48 8B 41" };
/// `(handle)`: the streamer lets one thing go, if nothing uses it.
const LET_GO: Code = Code {
    name: "the streamer's release",
    rva: 0x4F6_65F0,
    bytes: "56 48 83 EC 20 89 CE E8 ?? ?? ?? ?? 48 89 C1 89 F2 45 31 C0 48 83 C4 20 5E E9",
};
const LET_GO_BODY: Code = Code {
    name: "the streamer's release, its body",
    rva: 0xE_9520,
    bytes: "41 57 41 56 41 55 41 54 56 57 55 53 48 81 EC D8 04 00 00 89 D6 81 E6 FF FF FF 0F",
};
pub(super) const SITES: [&Code; 6] = [&LOOKUP, &RESERVE, &INFO_NEW, &ALLOCATE, &LET_GO, &LET_GO_BODY];

/// +0 the infos, +8 their size, +0xC the room, +0x10 those in use, +0x20 the free list's head.
const INFO_POOL: usize = 0x98F_14D0;
const INFO_LIST_EMPTY: u32 = 0x1_FFFE;
const INFO: usize = 0xC0;
/// What of an info is the model's own: bounds, distances, slot, key, kind, flags. The rest (lists,
/// counts, a heap block) is as the maker leaves it.
const DEFINITION: [(usize, usize); 2] = [(0x08, 0x90), (0x98, 0xA8)];
/// +4 the bucket count, then buckets of 0x58; in one, +0x48 the rows {key, file} by key, +0x50 how
/// many, +0x52 the room (both u16).
const MODELS: usize = 0x76D_5CD0;
/// +0 the cells, +8 their size, +0xC the room, +0x10 those in use.
const MODEL_TABLE: usize = 0x76D_5C98;
const DRAWABLE_STORE: usize = 0xA92_E7D0;
const MODULES: usize = 0xABC_D210;
const MODEL_INFO_MODULE: usize = 0xAB5_D128;
/// The streamer's tables by handle.
const STREAM_CAP: usize = 0xABC_C590;
const STREAM_OF: usize = 0xABC_C598;
const REGISTERED_BITS: usize = 0xABC_C5A0;
const DEPENDENCY_BITS: usize = 0xABC_C5B0;
/// +0x16850 the bitmap of what is loaded, by handle.
const MANAGER: usize = 0x764_B240;
const SLOT: u32 = 0x3F_FFFF;

/// A key the title knows.
#[derive(Clone, Copy, Debug)]
pub(super) struct Made {
    key: u64,
    pub(super) slot: u32,
    pub(super) info: usize,
    tagged: u32,
    shape: usize,
    model: usize,
}

/// A store's or table's part of the streamer's handles.
#[derive(Clone, Copy)]
struct Handles {
    first: u32,
    room: u32,
}

impl Handles {
    fn new(first: u32, room: u32, all: u32) -> R<Handles> {
        if room == 0 || room > SLOT || all > 0x1000_0000 || first.checked_add(room).is_none_or(|end| end > all) {
            return Err("handles beyond the stream table".into());
        }
        Ok(Handles { first, room })
    }

    fn of(self, i: u32) -> R<usize> {
        if i >= self.room { Err("a slot beyond its store".into()) } else { Ok((self.first + i) as usize) }
    }
}

fn lookup(base: usize, key: u64) -> R<(usize, u32)> {
    let mut tagged = [u32::MAX; 4];
    // SAFETY: the bytes were compared (`supported`); it reads its store and writes the index.
    let info = unsafe { LOOKUP.call(base, &[key, tagged.as_mut_ptr() as u64, 0]) }.ok_or("the model lookup faulted")?;
    Ok((info as usize, tagged[0]))
}

/// Whether the title knows the template: some keys only once they are asked for.
pub(super) fn template_known(base: usize) -> R<bool> {
    let _held = Held::take(base).ok_or("the title's lock is not there")?;
    Ok(lookup(base, TEMPLATE)?.0 != 0)
}

fn bitmap(base: usize, rva: usize, handles: u32) -> R<Bits> {
    let [words, bits]: [u32; 2] = at(base + rva + 8)?;
    if bits < handles || words < bits.div_ceil(32) {
        return Err("a stream bitmap is shorter than its table".into());
    }
    Bits::new(at(base + rva)?, handles)
}

fn loaded_bits(base: usize) -> R<Bits> {
    let manager: usize = at(base + MANAGER)?;
    Bits::new(at(manager + 0x16850)?, at(base + STREAM_CAP)?)
}

/// Rows of a bucket with one more, and how many it then has.
struct Rows {
    bucket: usize,
    count: u16,
    /// Where they go: over the old ones, or a block of ours of this room.
    place: Result<usize, u16>,
    rows: Vec<[u64; 2]>,
}

impl Rows {
    fn with(base: usize, key: u64, like: u64) -> R<Rows> {
        let count: u32 = at(base + MODELS + 4)?;
        if count == 0 {
            return Err("the model store is empty".into());
        }
        let bucket = |k: u64| base + MODELS + 8 + 0x58 * (k % u64::from(count)) as usize;
        let read = |b: usize| -> R<(usize, Vec<[u64; 2]>, u16)> {
            let (rows, n, room): (usize, u16, u16) = (at(b + 0x48)?, at(b + 0x50)?, at(b + 0x52)?);
            if n > room || (n != 0 && rows == 0) {
                return Err("a bucket holds more rows than its room".into());
            }
            Ok((rows, (0..usize::from(n)).map(|i| at(rows + 16 * i)).collect::<R<_>>()?, room))
        };
        let file = {
            let rows = read(bucket(like))?.1;
            let i = rows.binary_search_by_key(&like, |r| r[0]).map_err(|_| "the template names no file")?;
            rows[i][1] & 0xFFFF_FFFF
        };
        let b = bucket(key);
        may_write("bucket", b + 0x48, 12, 8)?;
        let (place, mut rows, room) = read(b)?;
        let Err(i) = rows.binary_search_by_key(&key, |r| r[0]) else { return Err("the file map already has the key".into()) };
        rows.insert(i, [key, file]);
        let n = rows.len();
        let place = if n <= usize::from(room) && may_write("bucket's rows", place, 16 * n, 8).is_ok() {
            Ok(place)
        } else {
            Err(u16::try_from((usize::from(room).max(8) * 2).min(65_535)).ok().filter(|&r| usize::from(r) >= n).ok_or("a bucket is full")?)
        };
        Ok(Rows { bucket: b, count: n as u16, place, rows })
    }

    fn publish(self) -> R<()> {
        let Rows { bucket, count, place, mut rows } = self;
        match place {
            Ok(at) => {
                // From the last down, as no reader without the lock may miss one that was there.
                for (i, row) in rows.iter().enumerate().rev() {
                    set("bucket's row", at + 16 * i, *row)?;
                }
                set("bucket's count", bucket + 0x50, count)
            }
            Err(room) => {
                rows.resize(usize::from(room), [0; 2]);
                // The title's from now on; the old rows stay as they were for who reads them.
                let fresh = Box::leak(rows.into_boxed_slice()).as_ptr() as usize;
                set("bucket's rows", bucket + 0x48, fresh)?;
                set("bucket's count and room", bucket + 0x50, [count, room])
            }
        }
    }
}

/// Makes the key known, or says why not. After an error past the first allocation, a slot of the
/// store is lost for the session: the caller stops then.
pub(super) fn make(base: usize, n: usize) -> R<Made> {
    let key = key(n);
    let _held = Held::take(base).ok_or("the title's lock is not there")?;
    if lookup(base, key)?.0 != 0 {
        return Err("the title already has a model under our key".into());
    }
    let (like, like_tag) = lookup(base, TEMPLATE)?;
    if like == 0 {
        return Err("the template is not known".into());
    }

    // Everything is read and checked before anything is taken.
    if at::<u8>(like + 0x84)? & 7 != 2 {
        return Err("the template is not a drawable".into());
    }
    let store = base + DRAWABLE_STORE;
    if at::<usize>(at::<usize>(store)? + 0xE0)? != base + ALLOCATE.rva {
        return Err("the drawable store has another allocate".into());
    }
    let handles: u32 = at(base + STREAM_CAP)?;
    if at::<u32>(base + STREAM_CAP + 4)? != handles {
        return Err("the stream table's sizes disagree".into());
    }
    let shapes = Handles::new(at(store + 8)?, at(store + 0x44)?, handles)?;
    if at::<u32>(store + 0x48)? >= shapes.room {
        return Err("the drawable store is full".into());
    }
    let like_slot: u32 = at(like + 0x58)?;
    let like_shape = shapes.of(like_slot & SLOT)?;
    let records: usize = at(store + 0x80)?;
    may_write("shape records", records, shapes.room as usize * 16, 8)?;
    may_write("shape cells", at(store + 0x38)?, shapes.room as usize * 8, 8)?;
    let record = |slot: u32| -> R<(u64, u32)> { Ok((at(records + 16 * slot as usize)?, at(records + 16 * slot as usize + 8)?)) };
    if record(like_slot & SLOT)? != (TEMPLATE, like_slot & SLOT) {
        return Err("the template's record is not its own".into());
    }

    let table = base + MODEL_TABLE;
    let (cells, size, room): (usize, u32, u32) = (at(table)?, at(table + 8)?, at(table + 0xC)?);
    let module_no: u32 = at(base + MODEL_INFO_MODULE)?;
    if size != 8 || module_no > 0x3F || (like_tag >> 22) & 0x3F != module_no {
        return Err("the model table is not as expected".into());
    }
    let module: usize = at(at::<usize>(base + MODULES)? + 8 * module_no as usize)?;
    if at::<u32>(module + 0x44)? != room {
        return Err("the model table and its module disagree".into());
    }
    let models = Handles::new(at(module + 8)?, room, handles)?;
    if at::<u32>(table + 0x10)? >= room {
        return Err("the model table is full".into());
    }
    let like_model = models.of(like_tag & SLOT)?;
    if shapes.first < models.first + models.room && models.first < shapes.first + shapes.room {
        return Err("the stream handles overlap".into());
    }
    may_write("model cells", cells, room as usize * 8, 8)?;
    let streams: usize = at(base + STREAM_OF)?;
    may_write("stream entries", streams, handles as usize * 4, 4)?;
    let (registered, dependency) = (bitmap(base, REGISTERED_BITS, handles)?, bitmap(base, DEPENDENCY_BITS, handles)?);
    let (loaded, model_loaded) = (loaded_bits(base)?, Bits::new(at(module + 0x38)?, room)?);
    let like_streams = [like_shape, like_model].map(|h| -> R<(u32, bool, bool)> {
        Ok((at(streams + 4 * h)?, registered.read(h)?, dependency.read(h)?))
    });
    let [shape_stream, model_stream] = like_streams;
    let (shape_stream, model_stream) = (shape_stream?, model_stream?);

    let pool: usize = at(base + INFO_POOL)?;
    let (infos, info_size, info_room, used): (usize, u32, u32, u32) = (at(pool)?, at(pool + 8)?, at(pool + 0xC)?, at(pool + 0x10)?);
    let in_pool = |info: usize| {
        info.checked_sub(infos).is_some_and(|off| off % INFO == 0 && off / INFO < info_room as usize)
    };
    if info_size as usize != INFO || info_room > SLOT || !in_pool(like) {
        return Err("the model info pool is not as expected".into());
    }
    // An empty pool stops the game: some room is left for its own.
    if at::<u32>(pool + 0x20)? == INFO_LIST_EMPTY || used.saturating_add((info_room / 16).max(256)) >= info_room {
        return Err(format!("the model info pool is nearly full ({used} of {info_room})"));
    }
    let mut definition = [0u8; INFO];
    for (i, b) in definition.chunks_exact_mut(16).enumerate() {
        b.copy_from_slice(&at::<[u8; 16]>(like + 16 * i)?);
    }
    // Its own key; and no physics, which the title makes for the key at its first load.
    definition[0x60..0x68].copy_from_slice(&key.to_le_bytes());
    definition[0x08..0x10].fill(0);
    let maker = base + INFO_NEW.rva;
    let type_of = (maker + 0xF).wrapping_add_signed(at::<i32>(maker + 0xB)? as isize);
    let rows = Rows::with(base, key, TEMPLATE)?;

    // From here on, what is taken is not given back.
    let mut tagged = [u32::MAX; 4];
    // SAFETY: the store's own allocate (compared), under the lock the title's natives hold.
    unsafe { ALLOCATE.call(base, &[store as u64, tagged.as_mut_ptr() as u64, 0, key]) }.ok_or("the allocate faulted")?;
    let slot = tagged[0] & SLOT;
    let shape = shapes.of(slot)?;
    if record(slot)? != (key, slot) {
        return Err("the store did not name our slot".into());
    }
    let vtable = [0usize, type_of];
    let def = [vtable.as_ptr() as usize];
    // SAFETY: as above; the maker reads the type through the def's vtable.
    let info = unsafe { INFO_NEW.call(base, &[0, def.as_ptr() as u64]) }.ok_or("the info maker faulted")? as usize;
    if !in_pool(info) || get::<usize>(info) != get::<usize>(like) {
        return Err("the title made another kind of model info".into());
    }
    may_write("model info", info, INFO, 8)?;
    definition[0x58..0x5C].copy_from_slice(&((like_slot & !SLOT) | slot).to_le_bytes());
    for (from, to) in DEFINITION {
        for i in (from..to).step_by(8) {
            set("model info", info + i, <[u8; 8]>::try_from(&definition[i..i + 8]).expect("eight bytes"))?;
        }
    }
    let ours = [0u32, 0, 0, module_no];
    let mut tagged = [u32::MAX; 4];
    // SAFETY: as above.
    unsafe { RESERVE.call(base, &[ours.as_ptr() as u64, tagged.as_mut_ptr() as u64, 0, key]) }.ok_or("the reserve faulted")?;
    let tagged = tagged[0];
    let cell = tagged & SLOT;
    let model = models.of(cell)?;
    if (tagged >> 22) & 0x3F != module_no {
        return Err("the model table gave a cell of another module".into());
    }

    // The streamer first, the pointer next, the file last: whoever finds the key finds it whole.
    set("model info's cell", info + 0x5C, tagged)?;
    for (h, (entry, reg, dep)) in [(shape, shape_stream), (model, model_stream)] {
        set("stream entry", streams + 4 * h, entry)?;
        registered.set(h, reg);
        dependency.set(h, dep);
        loaded.set(h, false);
    }
    model_loaded.set(cell as usize, false);
    set("model cell", cells + 8 * cell as usize, info)?;
    rows.publish()?;
    if lookup(base, key)? != (info, tagged) {
        return Err("the title does not find the key we made".into());
    }
    MADE.fetch_add(1, Ordering::Relaxed);
    Ok(Made { key, slot, info, tagged, shape, model })
}

/// Keys made this session.
static MADE: AtomicUsize = AtomicUsize::new(0);

pub(super) fn made() -> usize {
    MADE.load(Ordering::Relaxed)
}

impl Made {
    /// Whether the title still has it as we made it.
    fn ours(&self, base: usize) -> R<()> {
        if lookup(base, self.key)? != (self.info, self.tagged)
            || at::<u32>(self.info + 0x58)? & SLOT != self.slot
            || at::<u64>(self.info + 0x60)? != self.key
        {
            return Err("the title's model under our key is no longer ours".into());
        }
        Ok(())
    }

    /// What its slot holds, once loaded.
    pub(super) fn drawable(&self, base: usize) -> Option<usize> {
        let cells: usize = get(base + DRAWABLE_STORE + 0x38)?;
        get::<usize>(cells + 8 * self.slot as usize).filter(|&d| d != 0)
    }

    /// Has the streamer let the model go, then its shape; whether both are out. The shape's own
    /// remove is never called: a worker of the title then reads the emptied slot (FasterMP, live).
    pub(super) fn out(&self, base: usize) -> R<bool> {
        let _held = Held::take(base).ok_or("the title's lock is not there")?;
        self.ours(base)?;
        let loaded = loaded_bits(base)?;
        for h in [self.model, self.shape] {
            if loaded.read(h)? {
                // SAFETY: the title's own (compared); it does nothing while something uses it.
                unsafe { LET_GO.call(base, &[h as u64]) }.ok_or("the streamer's release faulted")?;
                if loaded.read(h)? {
                    return Ok(false);
                }
            }
        }
        Ok(self.drawable(base).is_none())
    }
}
