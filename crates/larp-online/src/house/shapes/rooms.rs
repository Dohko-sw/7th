//! The interiors of the game's own world, as its pool has them: where each stands, which model it
//! is, and once it is loaded its rooms and the ways between them. What is where comes from
//! FasterMP's `interior_readout.rs` (GPL-3.0) and from the commands that read the same. Only read.

use std::sync::OnceLock;

use super::IMAGE;
use super::mem::{Code, copy, get};

const POOL: usize = 0x9E5_76C8;
/// In one of the pool's cells: where it stands, its model, how far its loading is, and what there
/// is of it once loaded.
const AT: usize = 0x20;
const MODEL: usize = 0x110;
const STAGE: usize = 0xC1;
const LIVE: usize = 0xC8;
const CELL: usize = 0x118;
/// Above this stage the game says it is ready.
const READY: u8 = 3;
const DEFINITION: usize = 0x20;
/// An entity's axes, one after the other, then its place.
const AXES: usize = 0x60;
const ROOMS: usize = 0xD8;
const PORTALS: usize = 0xE0;
const ROOM: usize = 0x70;
const PORTAL: usize = 0x58;
const MOST_CELLS: u32 = 20_000;
const MOST: u16 = 512;

const SITES: [Code; 2] = [
    Code { name: "the place and the model of an interior", rva: 0x3EB_14B0, bytes: "C5 F8 57 C0 89 C8 C5 F8 29 02 49 C7 00 00 00 00 00 C1 E8 08 4C 8B 0D FD 61 FA 05" },
    Code { name: "the test of an interior that is ready", rva: 0x3EA_0540, bytes: "56 48 83 EC 20 89 CE E8 ?? ?? ?? ?? 84 C0 74 40 48 8B 05 71 71 FB 05" },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Interior {
    pub slot: u32,
    pub model: u64,
    pub at: [f32; 3],
    pub ready: bool,
}

/// A room, in the interior's own axes; the first is the outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Room {
    pub name: u32,
    pub flags: u32,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Inside {
    pub rooms: Vec<Room>,
    /// As the game has them: not all of it is known.
    pub portals: Vec<Vec<u8>>,
    /// Its axes in the world; None: not read where they are for everything else.
    pub axes: Option<[[f32; 3]; 3]>,
    /// The first bytes of its cell.
    pub cell: Vec<u8>,
}

impl Inside {
    /// A place of its own, in the world.
    pub fn world(&self, at: [f32; 3], p: [f32; 3]) -> [f32; 3] {
        let axes = self.axes.unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        std::array::from_fn(|k| at[k] + (0..3).map(|i| axes[i][k] * p[i]).sum::<f32>())
    }
}

fn pool() -> Option<usize> {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    let &(base, size) = IMAGE.get()?;
    let known = || {
        let other = SITES.iter().find(|s| !s.callable(base));
        if let Some(s) = other {
            tracing::warn!("online: interiors: {} is not what build 1.0.2.1 has there: they are not listed", s.name);
        }
        other.is_none()
    };
    (size >= super::DATA_END && *KNOWN.get_or_init(known)).then(|| pointer(base + POOL)).flatten()
}

fn pointer(at: usize) -> Option<usize> {
    get::<usize>(at).filter(|p| (0x1_0000..0x8000_0000_0000).contains(p))
}

/// All the game has in its pool now; `None`: not on this build.
pub(crate) fn all() -> Option<Vec<Interior>> {
    listed(pool()?)
}

fn listed(pool: usize) -> Option<Vec<Interior>> {
    let (cells, size) = (pointer(pool)?, get::<u32>(pool + 8)? as usize);
    let count = get::<u32>(pool + 0xC).filter(|n| (1..=MOST_CELLS).contains(n))?;
    let used = get::<u32>(pool + 0x30)?;
    let marks = copy(pointer(pool + 0x28)?, count as usize * 4)?;
    if !(CELL..0x4000).contains(&size) {
        return None;
    }
    let mark = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap_or_default());
    let there = (0..count).zip(marks.chunks_exact(4)).filter(|(_, m)| !mark(m) & used == 0);
    let one = |slot: u32| {
        let cell = cells + slot as usize * size;
        let at = get::<[f32; 3]>(cell + AT).filter(|p| p.iter().all(|v| v.is_finite()))?;
        Some(Interior { slot, model: get(cell + MODEL)?, at, ready: get::<u8>(cell + STAGE)? > READY })
    };
    Some(there.filter_map(|(slot, _)| one(slot)).collect())
}

/// What is in this one, when it is still the same and loaded.
pub(crate) fn inside(of: &Interior) -> Option<Inside> {
    let pool = pool()?;
    let now = listed(pool)?;
    now.iter().find(|i| i.slot == of.slot && i.model == of.model && i.at == of.at && i.ready)?;
    opened(pointer(pool)? + of.slot as usize * get::<u32>(pool + 8)? as usize)
}

fn opened(cell: usize) -> Option<Inside> {
    let live = pointer(cell + LIVE)?;
    let what = pointer(live + DEFINITION)?;
    let rooms = table(what + ROOMS, ROOM)?;
    let word = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap_or_default());
    let place = |b: &[u8], at: usize| std::array::from_fn(|k| f32::from_bits(word(b, at + k * 4)));
    let rooms: Vec<Room> = rooms.iter().map(|b| Room { name: word(b, 0), flags: word(b, 0x3C), min: place(b, 0x10), max: place(b, 0x20) }).collect();
    let at = get::<[f32; 3]>(cell + AT)?;
    let axes = || {
        let rows = copy(live + AXES, 0x40)?;
        let near = place(&rows, 0x30).iter().zip(at).all(|(a, b): (&f32, f32)| (a - b).abs() < 0.05);
        let axes: [[f32; 3]; 3] = std::array::from_fn(|i| place(&rows, i * 0x10));
        let one = |v: &[f32; 3]| ((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() - 1.0).abs() < 0.01;
        (near && axes.iter().all(one)).then_some(axes)
    };
    Some(Inside { rooms, portals: table(what + PORTALS, PORTAL).unwrap_or_default(), axes: axes(), cell: copy(cell, CELL)? })
}

/// The items of one of its definition's tables.
fn table(at: usize, size: usize) -> Option<Vec<Vec<u8>>> {
    let table = pointer(at)?;
    let count = get::<u16>(table + 8).filter(|n| (1..=MOST).contains(n))? as usize;
    Some(copy(pointer(table)?, count * size)?.chunks_exact(size).map(<[u8]>::to_vec).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(b: &mut [u8], at: usize, v: &[u8]) {
        b[at..at + v.len()].copy_from_slice(v);
    }

    fn floats(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|f| f.to_le_bytes()).collect()
    }

    fn ptr(b: &[u8]) -> [u8; 8] {
        (b.as_ptr() as usize).to_le_bytes()
    }

    #[test]
    fn the_interiors_of_the_pool_and_their_rooms_are_read_where_they_stand() {
        const SIZE: usize = 0x140;
        // A room of 4 by 3, turned a quarter.
        let mut rooms = vec![0u8; ROOM * 2];
        set(&mut rooms, ROOM, &7u32.to_le_bytes());
        set(&mut rooms, ROOM + 0x10, &floats(&[0.0, 0.0, 0.0]));
        set(&mut rooms, ROOM + 0x20, &floats(&[4.0, 3.0, 2.5]));
        let mut table = vec![0u8; 16];
        set(&mut table, 0, &ptr(&rooms));
        set(&mut table, 8, &2u16.to_le_bytes());
        let mut what = vec![0u8; 0x100];
        set(&mut what, ROOMS, &ptr(&table));
        let mut live = vec![0u8; 0x100];
        set(&mut live, DEFINITION, &ptr(&what));
        set(&mut live, AXES, &floats(&[0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 5.0, 1.0]));
        let mut cells = vec![0u8; SIZE * 3];
        for slot in [0, 2] {
            set(&mut cells, slot * SIZE + AT, &floats(&[10.0, 20.0, 5.0]));
            set(&mut cells, slot * SIZE + MODEL, &(slot as u64 + 1).to_le_bytes());
        }
        cells[2 * SIZE + STAGE] = 4;
        set(&mut cells, 2 * SIZE + LIVE, &ptr(&live));
        let marks = [0x8000_0001u32, 1, 0x8000_0003].map(u32::to_le_bytes).concat();
        let mut pool = vec![0u8; 0x40];
        set(&mut pool, 0, &ptr(&cells));
        set(&mut pool, 8, &(SIZE as u32).to_le_bytes());
        set(&mut pool, 0xC, &3u32.to_le_bytes());
        set(&mut pool, 0x28, &ptr(&marks));
        set(&mut pool, 0x30, &0x8000_0000u32.to_le_bytes());

        let all = listed(pool.as_ptr() as usize).unwrap();
        assert_eq!(all.iter().map(|i| (i.slot, i.model, i.ready)).collect::<Vec<_>>(), [(0, 1, false), (2, 3, true)]);
        assert!(opened(cells.as_ptr() as usize).is_none(), "not loaded");
        let it = opened(cells.as_ptr() as usize + 2 * SIZE).unwrap();
        assert_eq!((it.rooms.len(), it.rooms[1].name, it.rooms[1].max), (2, 7, [4.0, 3.0, 2.5]));
        assert_eq!(it.world(all[1].at, [4.0, 0.0, 1.0]), [10.0, 24.0, 6.0]);
        // Its axes are believed only beside its own place.
        set(&mut live, AXES + 0x30, &floats(&[0.0, 0.0, 0.0]));
        let mut cells = cells.clone();
        set(&mut cells, 2 * SIZE + LIVE, &ptr(&live));
        assert!(opened(cells.as_ptr() as usize + 2 * SIZE).unwrap().axes.is_none());
    }

    #[test]
    fn without_the_title_there_are_none() {
        assert!(all().is_none());
    }
}
