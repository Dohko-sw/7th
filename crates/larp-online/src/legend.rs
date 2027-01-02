//! How one icon of ours looks, and the rows of the list beside the map.
//!
//! An icon keeps its size and its two colours in its own record. A bigger one is the pair of sizes
//! the game works out from the picture, times ours: worked out anew each time, never from what is
//! there, so it does not grow. The list beside the map shows the icons whose number is in one of
//! eight lists of the game's; the second of them is the player's own tab. The game's functions put a
//! number in and take it out, and tell the map. What the tab draws must also have a style of the
//! game's among its own: one is added to the icon's names of styles, which changes nothing else.
//!
//! The layouts, the functions and that list are VI:MP's (GPL-3.0, `client/blip_scale.h`,
//! `client/blip_legend.h`), after VISE (MIT), seen there in the game. Build 1.0.2.1 only: what is
//! read by or called is compared first. If it is not as it should be, or once a call fails, the
//! icons stay as the game makes them, and off the list.

use larp_weather::game::read;

use crate::clothes::Held;
use crate::engine::{Site, guarded, same};

unsafe extern "C" {
    fn larp_online_icon_dress(pool_at: usize, sizes_at: usize, id: u32, times: f32, paint: *const u32) -> i32;
    fn larp_online_icon_key(pool_at: usize, id: u32, key: u32, on: i32, keys_at: *mut u64) -> i32;
    fn larp_online_listed(registry_at: usize, list: i32, id: u32, registry: *mut u64) -> i32;
}

/// What the sizes of a picture are worked out to: two pairs of a wanted size and a most.
const SIZES: usize = 0x999_AB38;
const REGISTRY: usize = 0x9E2_4DC0;
/// `(registry, icon, list)`
const ADD: usize = 0x1B9_62E0;
const TAKE: usize = 0x16C_3380;
/// `(names of styles, how many at least)`
const RESERVE: usize = 0xC1_CB80;
/// The registry's own lock, in it.
const LOCK_AT: usize = 0x10;
/// The player's own tab.
const OWN_LIST: i32 = 1;
/// The style of the game's, for its letter boxes, that the filter of that tab lets through.
const KEY: u32 = 0xA40B_0CC4;

/// Where the game uses the size, the colours and the picture of an icon.
const LOOKS: [Site; 7] = [
    Site { name: "an icon's number", rva: 0x2A5_8495, bytes: &[0x89, 0x8E, 0x40, 0x01, 0, 0] },
    Site { name: "an icon with work left", rva: 0x2A5_7230, bytes: &[0xC6, 0x80, 0x4B, 0x01, 0, 0, 0x01] },
    Site { name: "an icon's picture", rva: 0x130_17C2, bytes: &[0x48, 0x89, 0x46, 0x20, 0x48, 0x85, 0xC0] },
    Site { name: "the sizes wanted", rva: 0x130_17FF, bytes: &[0xC5, 0xF8, 0x10, 0x0D, 0x31, 0x93, 0x69, 0x08] },
    Site { name: "a picture's size", rva: 0x130_1823, bytes: &[0xC5, 0xFA, 0x10, 0x40, 0x20, 0xC5, 0xFA, 0x5F, 0x40, 0x24] },
    Site { name: "an icon's size", rva: 0x130_1836, bytes: &[0xC5, 0xF0, 0x59, 0xC0, 0xC5, 0xF8, 0x5D, 0xC2, 0xC5, 0xF8, 0x13, 0x46, 0x28] },
    Site { name: "an icon's colours", rva: 0x2A5_E58F, bytes: &[0x8B, 0x8E, 0xF4, 0, 0, 0, 0x44, 0x8B, 0xB6, 0xF0, 0, 0, 0] },
];
const LISTS: [Site; 11] = [
    Site { name: "put in a list", rva: 0x1B9_62C0, bytes: &[0x48, 0x8B, 0x05, 0xF9, 0xEA, 0x28, 0x08, 0x44, 0x8B, 0x41, 0x08, 0x8B, 0x92, 0x40, 0x01] },
    Site { name: "taken from a list", rva: 0x16C_32B0, bytes: &[0x48, 0x8B, 0x05, 0x09, 0x1B, 0x76, 0x08, 0x44, 0x8B, 0x41, 0x08, 0x8B, 0x92, 0x40, 0x01] },
    Site { name: "ADD_TO_LIST", rva: ADD, bytes: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x44, 0x89, 0x44, 0x24, 0x24] },
    Site { name: "TAKE_FROM_LIST", rva: TAKE, bytes: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x44, 0x89, 0x44, 0x24, 0x24] },
    Site { name: "a list's layout", rva: 0x226_C9F5, bytes: &[0x48, 0x69, 0xC9, 0x90, 0x01, 0, 0, 0x48, 0x01, 0xCF, 0x48, 0x8D, 0x5C, 0xC7, 0x18] },
    Site { name: "the map told of a change", rva: 0x1B9_6530, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x40, 0x48, 0x8D, 0x74, 0x24, 0x28, 0xBA, 0x75, 0, 0x04, 0xE2] },
    Site { name: "RESERVE", rva: RESERVE, bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x4C, 0x8D, 0x74, 0x24, 0x20] },
    Site { name: "an icon's styles", rva: 0x2A5_6F11, bytes: &[0x8B, 0x57, 0x44, 0x48, 0x8D, 0x4F, 0x40, 0x85, 0xD2, 0x75, 0x06, 0x89, 0xB7, 0x88] },
    Site { name: "room for a style", rva: 0x2A5_6F26, bytes: &[0x83, 0xC2, 0x04, 0xE8, 0x52, 0x5C, 0x1C, 0xFE] },
    Site { name: "the styles a filter reads", rva: 0x2A5_D766, bytes: &[0x8B, 0x4E, 0x44, 0x48, 0x8B, 0x56, 0x48, 0xE8, 0xEE, 0xFC, 0xFF, 0xFF] },
    Site {
        name: "the styles the map's filter reads",
        rva: 0x2A7_2CF7,
        bytes: &[0x48, 0x8B, 0x47, 0x48, 0x8B, 0x4F, 0x44, 0x89, 0xD3, 0x4D, 0x89, 0xC8, 0x48, 0x89, 0xC2, 0xE8, 0x55, 0xA7, 0xFE, 0xFF],
    },
];

/// How an icon of ours is to look: its size, 1.0 the game's, and the colours of its picture and of
/// the pin behind it, four bytes each, red first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub times: f32,
    pub paint: [u32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dressed {
    Yes,
    /// The game still has work left on it.
    NotYet,
    /// The icon is gone, or nothing can be read.
    No,
}

pub(crate) struct Legend {
    base: usize,
    pool: Option<usize>,
    /// Whether the icons' looks, and the lists, are what this build has; `None`: not compared yet.
    looks: Option<bool>,
    lists: Option<bool>,
}

fn all_there(base: usize, sites: &[Site], lost: &str) -> bool {
    let bad = sites.iter().find(|s| !same(base + s.rva, s.bytes));
    if let Some(s) = bad {
        tracing::warn!("online: {} is not what build 1.0.2.1 has there: {lost}", s.name);
    }
    bad.is_none()
}

impl Legend {
    /// `pool`: where the game keeps its icons, when that was checked.
    pub(crate) fn at(base: usize, pool: Option<usize>) -> Legend {
        Legend { base, pool, looks: None, lists: None }
    }

    pub(crate) fn dresses(&mut self) -> bool {
        let base = self.base;
        self.pool.is_some() && *self.looks.get_or_insert_with(|| all_there(base, &LOOKS, "our icons keep the game's size"))
    }

    pub(crate) fn lists(&mut self) -> bool {
        let base = self.base;
        self.dresses() && *self.lists.get_or_insert_with(|| all_there(base, &LISTS, "none of ours in the list beside the map"))
    }

    /// Gives each icon its look; `None`: not now, or not in this build.
    pub(crate) fn dress(&mut self, all: &[(u32, Look)]) -> Option<Vec<Dressed>> {
        if all.is_empty() || !self.dresses() {
            return None;
        }
        let pool = self.pool?;
        let _held = Held::take(self.base)?;
        let one = |&(icon, look): &(u32, Look)| {
            // SAFETY: guarded, under the map's lock; the pool and the sizes are where the checked
            // sites have them, and `paint` holds the two it reads.
            match unsafe { larp_online_icon_dress(pool, self.base + SIZES, icon, look.times, look.paint.as_ptr()) } {
                1 => Dressed::Yes,
                0 => Dressed::NotYet,
                _ => Dressed::No,
            }
        };
        Some(all.iter().map(one).collect())
    }

    /// Puts icons in the list, or takes them out, in this order; `None`: not now or not in this
    /// build. `false` for one that could not be.
    pub(crate) fn list(&mut self, all: &[(u32, bool)]) -> Option<Vec<bool>> {
        if all.is_empty() || !self.lists() {
            return None;
        }
        let pool = self.pool?;
        let _map = Held::take(self.base)?;
        let registry = read::<usize>(self.base + REGISTRY).filter(|&r| r != 0 && read::<u8>(r + 0x30) == Some(0))?;
        let _lists = Held::of(self.base, registry + LOCK_AT)?;
        Some(all.iter().map(|&(icon, on)| self.one(pool, icon, on)).collect())
    }

    fn one(&mut self, pool: usize, icon: u32, on: bool) -> bool {
        let at = self.base + REGISTRY;
        let mut registry = 0;
        // SAFETY: guarded, under both locks; `registry` is ours.
        let mut is = || (unsafe { larp_online_listed(at, OWN_LIST, icon, &mut registry) }, registry);
        let (was, registry) = is();
        if was < 0 {
            return self.off("the lists could not be read");
        }
        // The icon first, for a row without one leads nowhere.
        if on && !self.key(pool, icon, true) {
            return false;
        }
        if (was == 1) != on {
            let what = if on { ADD } else { TAKE };
            if guarded(self.base, what, &[registry, icon as u64, OWN_LIST as u64]).is_none() || is().0 != on as i32 {
                return self.off("an icon could not be put in the list or taken out");
            }
        }
        if !on {
            self.key(pool, icon, false);
        }
        true
    }

    fn off(&mut self, why: &str) -> bool {
        tracing::warn!("online: the list beside the map: {why}: left alone from now on");
        self.lists = Some(false);
        false
    }

    /// Adds the style the tab lets through to those of an icon, or takes it off.
    fn key(&self, pool: usize, icon: u32, on: bool) -> bool {
        for _ in 0..2 {
            let mut keys = 0;
            // SAFETY: as in `one`.
            match unsafe { larp_online_icon_key(pool, icon, KEY, on as i32, &mut keys) } {
                1 => return true,
                // No room: the game makes some, four more as it does itself.
                2 => {
                    let Some(n) = read::<u32>(keys as usize + 4) else { return false };
                    if guarded(self.base, RESERVE, &[keys, n as u64 + 4]).is_none() {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        false
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    const ICON: u32 = 2 << 8 | 5;

    /// Three icons as the game keeps them, the last one in use, its picture 32 by 64.
    struct Map {
        icons: Vec<u32>,
        picture: Vec<u32>,
        keys: Vec<u32>,
        pool: [u64; 2],
        pool_at: usize,
        sizes: [f32; 4],
    }

    impl Map {
        fn new() -> Box<Map> {
            let mut m = Box::new(Map {
                icons: vec![0; 3 * 84],
                picture: vec![0; 16],
                keys: vec![7, 8, 0],
                pool: [0, 336 | 3 << 32],
                pool_at: 0,
                sizes: [64.0, 1.0, 128.0, 1.0],
            });
            m.picture[8..10].copy_from_slice(&[32f32.to_bits(), 64f32.to_bits()]);
            let (picture, keys) = (m.picture.as_ptr() as u64, m.keys.as_ptr() as u64);
            m.word(0xE0, picture);
            m.word(0x48, keys);
            m.set(0x40, 3);
            m.set(0x44, 2);
            m.set(0x140, ICON);
            m.pool[0] = m.icons.as_ptr() as u64;
            m.pool_at = m.pool.as_ptr() as usize;
            m
        }
        fn set(&mut self, at: usize, v: u32) {
            self.icons[2 * 84 + at / 4] = v;
        }
        fn word(&mut self, at: usize, v: u64) {
            self.set(at, v as u32);
            self.set(at + 4, (v >> 32) as u32);
        }
        fn get(&self, at: usize) -> u32 {
            self.icons[2 * 84 + at / 4]
        }
        fn size(&self) -> [f32; 2] {
            [0xE8, 0xEC].map(|at| f32::from_bits(self.get(at)))
        }
        fn dress(&self, icon: u32, times: f32) -> i32 {
            let paint = [0xFF11_1111, 0xFFF4_B69E];
            // SAFETY: the map above is laid out as the game's.
            unsafe { larp_online_icon_dress(&raw const self.pool_at as usize, self.sizes.as_ptr() as usize, icon, times, paint.as_ptr()) }
        }
        fn key(&self, on: bool) -> (i32, u64) {
            let mut at = 0;
            // SAFETY: as above.
            (unsafe { larp_online_icon_key(&raw const self.pool_at as usize, ICON, KEY, on as i32, &mut at) }, at)
        }
    }

    #[test]
    fn an_icon_gets_its_size_and_colours_and_never_grows_by_being_asked_again() {
        let mut m = Map::new();
        for _ in 0..3 {
            assert_eq!(m.dress(ICON, 1.5), 1);
            assert_eq!(m.size(), [1.5, 1.5], "64 wanted for 64, and at most 1 of 128 / 64");
        }
        assert_eq!([m.get(0xF0), m.get(0xF4)], [0xFF11_1111, 0xFFF4_B69E]);
        assert_eq!(m.dress(ICON, 1.0), 1);
        assert_eq!(m.size(), [1.0, 1.0], "back to the game's");
        assert_eq!(m.dress(ICON + 1, 2.0), -1, "another one took its place");
        assert_eq!(m.dress(9 << 8, 2.0), -1, "out of the pool");
        m.set(0x148, 1 << 24);
        assert_eq!(m.dress(ICON, 2.0), 0, "the game has work left on it");
        m.set(0x148, 0);
        m.word(0xE0, 0);
        assert_eq!(m.dress(ICON, 2.0), 0, "no picture yet");
        assert_eq!(m.size(), [1.0, 1.0]);
        for bad in [0.0, 9.0, f32::NAN] {
            assert!(m.dress(ICON, bad) < 0);
        }
    }

    #[test]
    fn the_style_of_the_tab_is_added_once_and_the_icons_own_are_kept() {
        let m = Map::new();
        assert_eq!(m.key(true).0, 1);
        assert_eq!(m.key(true).0, 1);
        assert_eq!((m.get(0x44), &m.keys[..]), (3, &[7, 8, KEY][..]));
        assert_eq!(m.key(false).0, 1);
        assert_eq!((m.get(0x44), &m.keys[..2]), (2, &[7, 8][..]));
        assert_eq!(m.key(false).0, 1, "not there: nothing to do");
        let mut full = Map::new();
        full.set(0x40, 2);
        let (room, at) = full.key(true);
        assert_eq!((room, at as usize), (2, full.icons.as_ptr() as usize + 2 * 336 + 0x40), "the game makes room");
        assert_eq!(full.get(0x44), 2, "nothing written past the end");
    }

    #[test]
    fn a_list_is_read_as_the_game_keeps_it() {
        let listed = |registry: &[u64; 8], list, icon| {
            let (at, mut got) = (registry.as_ptr() as usize, 0);
            // SAFETY: laid out as the game's.
            let is = unsafe { larp_online_listed(&raw const at as usize, list, icon, &mut got) };
            (is, got as usize == at)
        };
        let rows = [3u32, 4, 5];
        let mut group = vec![0u64; 0x190 / 8];
        // No list in any of its sixteen places but the third.
        group[0] = 0x8080_8080_8000_8080;
        group[1] = 0x8080_8080_8080_8080;
        let e = (0x10 + 2 * 0x18) / 8;
        group[e] = 1;
        group[e + 1] = 4 | 3 << 32;
        group[e + 2] = rows.as_ptr() as u64;
        let mut registry = [0u64; 8];
        registry[0] = 1;
        registry[1] = group.as_ptr() as u64;
        assert_eq!(listed(&registry, 1, 5), (1, true));
        assert_eq!(listed(&registry, 1, 6).0, 0);
        assert_eq!(listed(&registry, 2, 5).0, 0, "another list");
        registry[6] = 1;
        assert_eq!(listed(&registry, 1, 5).0, -1, "closed");
        registry[6] = 0;
        registry[0] = 3;
        assert_eq!(listed(&registry, 1, 5).0, -1, "no size the game uses");
    }

    #[test]
    fn nothing_is_done_in_a_build_that_is_not_the_known_one() {
        let other = vec![0u8; 0x1000];
        let mut l = Legend { base: other.as_ptr() as usize, pool: Some(1), looks: Some(false), lists: None };
        assert!(!l.dresses() && !l.lists());
        assert!(l.dress(&[(1, Look { times: 1.0, paint: [0; 2] })]).is_none() && l.list(&[(1, true)]).is_none());
        assert!(!Legend::at(0, None).lists());
    }
}
