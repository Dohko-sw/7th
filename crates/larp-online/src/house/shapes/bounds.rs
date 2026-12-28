//! The game kills a player who has been out of its map for 60 seconds, then every 5 seconds, and
//! every interior is out of it. From FasterMP's `stock_world.rs` (GPL-3.0), which found how: one
//! object holds the state (0 in the map, 1 and 2 further out), its update counts from the moment
//! state 2 began, and the setter with 0 is the game's own way back: it stops the count and clears
//! the mark that the time is up. A protected body dies all the same.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use super::IMAGE;
use super::mem::{Code, get};

/// Where the title keeps the pointer to the object, and the state in it.
const WATCH: usize = 0x78B_0B50;
const STATE: usize = 0x40;

const SETTER: Code = Code {
    name: "the setter of the map's bounds",
    rva: 0x5BB_0550,
    bytes: "56 57 48 83 EC 28 48 8B 35 F3 05 D0 01 48 85 F6 74 2E 48 83 C6 08 89 CF",
};

/// What else says that the state and the count are where they were read.
const SITES: [&Code; 4] = [
    &SETTER,
    &Code { name: "the setter's store of the state", rva: 0x5BB_0577, bytes: "8B 51 40 89 79 40" },
    &Code { name: "the setter's way back", rva: 0x5BB_05C5, bytes: "C6 47 28 00" },
    &Code {
        name: "the count out of the map",
        rva: 0x285_3AA9,
        bytes: "8B 0D B9 FC 0E 08 2B 4F 44 81 F9 60 EA 00 00 7C 04 C6 47 28 01",
    },
];

fn known(base: usize) -> bool {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    *KNOWN.get_or_init(|| {
        let other = SITES.iter().find(|s| !s.holds(base));
        if let Some(s) = other {
            tracing::warn!("online: home: {} is not what build 1.0.2.1 has there: one dies after a minute inside", s.name);
        }
        other.is_none()
    })
}

/// How far out of its map the game has the player; `None`: not known.
fn state(base: usize) -> Option<u32> {
    let watch = get::<usize>(base + WATCH).filter(|w| *w != 0)?;
    get::<u32>(watch + STATE)
}

/// Whether the game counts the player out, and is to be told they are not. Anything past 2 is not
/// the state this knows.
fn out(state: Option<u32>) -> bool {
    matches!(state, Some(1 | 2))
}

/// Each frame in an interior, on the script thread: the game is told the player is in its map.
pub(crate) fn stay_in() {
    static TOLD: AtomicU32 = AtomicU32::new(0);
    let Some(&(base, size)) = IMAGE.get() else { return };
    if size < super::DATA_END || !known(base) || !out(state(base)) {
        return;
    }
    // SAFETY: compared above; it takes the state alone, and the tick is on a script thread.
    let done = unsafe { SETTER.call(base, &[0]) };
    let told = TOLD.fetch_add(1, Relaxed) + 1;
    if told <= 3 || told.is_power_of_two() {
        let how = if done.is_some() { "told it they are not" } else { "it could not be told" };
        tracing::info!("online: home: the game has the player out of its map: {how} ({told} so far, now {:?})", state(base));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_states_out_of_the_map_are_answered() {
        assert_eq!([None, Some(0), Some(1), Some(2), Some(3)].map(out), [false, false, true, true, false]);
    }

    #[test]
    fn the_code_it_leans_on_is_all_compared() {
        let mut image = vec![0u8; 0x5BB_0700];
        let base = image.as_ptr() as usize;
        assert!(SITES.iter().all(|s| !s.holds(base)));
        for s in SITES {
            for (i, b) in s.bytes.split(' ').enumerate() {
                image[s.rva + i] = u8::from_str_radix(b, 16).unwrap();
            }
        }
        assert!(SITES.iter().all(|s| s.holds(base)));
    }

    #[test]
    fn without_the_title_nothing_is_done() {
        stay_in();
    }
}
