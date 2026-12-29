//! The doors of the game's own world: where they are, and whether their lock holds. The game keeps
//! them in a table by a name that is the same for every player. From FasterMP's `door_probe.rs`
//! (GPL-3.0), which found how. Only read here: a lock is turned with the game's own command.

use std::sync::OnceLock;

use super::IMAGE;
use super::mem::{Code, copy, get};
use crate::natives::MapDoor;

/// The table: how many buckets, then where they are. Sixteen marks and sixteen doors a bucket.
const TABLE: usize = 0x7C2_2880;
const BUCKET: usize = 0x110;
/// Where the title keeps the pointer to what moves in its world, and one of those.
const MOVING: usize = 0xABB_E2E8;
const MOVER: usize = 0x110;
/// The first word of a door, of what moves it, and of the object it is.
const DOOR: usize = 0x633_F2B0;
const MOVES: usize = 0x633_E180;
const OBJECT: usize = 0x653_5930;
const NOBODY: u32 = 0x1_FFFF;

const SITES: [Code; 5] = [
    Code { name: "the count of the doors", rva: 0x68_67F6, bytes: "8B 15 84 C0 59 07" },
    Code { name: "the table of the doors", rva: 0x68_6807, bytes: "48 8B 05 7A C0 59 07" },
    Code { name: "the way from a door to its object", rva: 0x3CE_3B52, bytes: "8B 4E 2C E8 86 68 7C 01" },
    Code { name: "the setter of a door's flags", rva: 0x3CD_5FF0, bytes: "56 57 48 83 EC 28 83 79 10 00" },
    Code { name: "the test of a door's lock", rva: 0x2C1_7F30, bytes: "89 CA 81 E2 00 00 28 00" },
];

fn known(base: usize) -> bool {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    *KNOWN.get_or_init(|| {
        let other = SITES.iter().find(|s| !s.holds(base));
        match other {
            Some(s) => tracing::warn!("online: doors: {} is not what build 1.0.2.1 has there: the world's doors stay as they are", s.name),
            None => tracing::info!("online: doors: the world's doors are known"),
        }
        other.is_none()
    })
}

fn pointer(at: usize) -> Option<usize> {
    get::<usize>(at).filter(|p| (0x1_0000..0x8000_0000_0000).contains(p))
}

/// Whether the lock holds, as the title tells it.
pub(crate) fn is_locked(flags: u32) -> bool {
    flags & MapDoor::LOCKED != 0 && flags & 0x28_0000 != 0x8_0000
}

/// The names and addresses in the table's bytes.
fn entries(bytes: &[u8]) -> impl Iterator<Item = (u64, usize)> + '_ {
    let word = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap_or_default());
    bytes.chunks_exact(BUCKET).flat_map(|b| b[..16].iter().zip(b[16..].chunks_exact(16))).filter_map(move |(&mark, pair)| {
        let (id, door) = (word(&pair[..8]), word(&pair[8..]) as usize);
        (mark < 128 && id != 0 && id as u8 & 127 == mark && (0x1_0000..0x8000_0000_0000).contains(&door)).then_some((id, door))
    })
}

/// Where a door stands, when it is loaded.
fn place(base: usize, moving: usize, door: usize, id: u64) -> Option<[f32; 3]> {
    let handle = get::<u32>(door + 0x2C).filter(|h| h & NOBODY != NOBODY)?;
    if pointer(door)? != base + DOOR || get::<u64>(door + 0x10)? != id {
        return None;
    }
    let i = (handle & NOBODY) as usize;
    if i >= get::<u32>(moving + 0xC)? as usize {
        return None;
    }
    // Not the one that was there before it.
    let tag = get::<u32>(pointer(moving + 0x28)? + i * 4)?;
    if tag & NOBODY != NOBODY || tag & 0x7FE_0000 != handle & 0xFFFE_0000 {
        return None;
    }
    let record = pointer(moving)? + i * MOVER;
    let object = pointer(record + 0x38).filter(|o| pointer(*o) == Some(base + OBJECT))?;
    (pointer(record)? == base + MOVES).then(|| get::<[f32; 3]>(object + 0x90)).flatten().filter(|at| at.iter().all(|v| v.is_finite()))
}

/// The loaded doors within `reach` metres; `None`: not on this build.
pub(crate) fn near(here: [f32; 3], reach: f32) -> Option<Vec<MapDoor>> {
    let &(base, size) = IMAGE.get()?;
    if size < super::DATA_END || !known(base) {
        return None;
    }
    let buckets = get::<u32>(base + TABLE).filter(|n| n.is_power_of_two() && *n <= 4_096)? as usize;
    let moving = pointer(base + MOVING)?;
    if get::<u32>(moving + 8) != Some(MOVER as u32) {
        return None;
    }
    let bytes = copy(pointer(base + TABLE + 8)?, buckets * BUCKET)?;
    let one = |(id, door)| {
        let at = place(base, moving, door, id)?;
        let far = (0..3).map(|k| (at[k] - here[k]).powi(2)).sum::<f32>().sqrt();
        (far <= reach).then(|| Some(MapDoor { id, at, flags: get::<u32>(door + 0x34)? })).flatten()
    };
    Some(entries(&bytes).filter_map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_is_read_as_the_title_reads_it() {
        assert!(is_locked(0x0100_0001) && is_locked(0x28_0001) && is_locked(0x20_0001));
        assert!(!is_locked(0) && !is_locked(0x8_0001) && !is_locked(0x20_0000));
    }

    #[test]
    fn only_what_the_table_marks_as_there_is_a_door() {
        let mut b = vec![0xFFu8; BUCKET * 2];
        let mut put = |bucket: usize, i: usize, mark: u8, id: u64, at: u64| {
            let b = &mut b[bucket * BUCKET..];
            b[i] = mark;
            b[16 + i * 16..24 + i * 16].copy_from_slice(&id.to_le_bytes());
            b[24 + i * 16..32 + i * 16].copy_from_slice(&at.to_le_bytes());
        };
        put(0, 0, 0x2D, 0xF812_AB5A_722A_B8AD, 0x2_0000);
        put(0, 3, 0x80, 0x2D, 0x2_0000);
        put(1, 15, 0x05, 0x85, 0x3_0000);
        put(1, 4, 0x06, 0x85, 0x3_0000);
        put(1, 5, 0x05, 0x85, 8);
        assert_eq!(entries(&b).collect::<Vec<_>>(), [(0xF812_AB5A_722A_B8AD, 0x2_0000), (0x85, 0x3_0000)]);
    }

    #[test]
    fn without_the_title_there_are_none() {
        assert!(near([0.0; 3], 100.0).is_none());
    }
}
