//! An icon of our own on the game's map: a letter in a disc, for which the game has nothing.
//!
//! An icon is a sprite, named by a hash. The game looks it up in one sorted list and draws the
//! picture its record names, which is in its store of pictures. So ours is a picture in the store, a
//! record, and a place in the list: the list is copied once with ours at its end, above every hash
//! of the game's, and the game is pointed at the copy. Neither the copy nor the record is ever
//! freed, for the game keeps pointers to both.
//!
//! All of it is FasterMP's (GPL-3.0-or-later, `mods/sixm/src/map_numbers.rs`, `game_picture.rs`),
//! seen there in the game; the layouts of the list and of the record, after VISE (MIT). Build
//! 1.0.2.1 only: what is called or read by is compared first, and if anything is not as it should
//! be there is no letter, and the icon is one of the game's.

use larp_weather::game::read;

use crate::clothes::{Held, joaat};
use crate::engine::{Site, guarded, guarded_10, same, taken_over, write_u32};

unsafe extern "C" {
    fn larp_online_write_u64(at: *mut u64, v: u64) -> i32;
}

/// The list of sprites: where it is, then how many there are and how many fit, 16 bits each.
pub(crate) const LIST: usize = 0x0999_A9C8;
/// The store of pictures, and what it starts with once it is built.
const STORE: usize = 0x0AB4_2E88;
const STORE_IS: usize = 0x061C_F7C0;

/// `(store, key)` -> bool
const KEY_EXISTS: usize = 0x01D5_A310;
/// `(0, description, 0, 2, source, 8, 0, 48 bytes, 0, 0)` -> texture
const CREATE_TEXTURE: usize = 0x0034_BEB0;
const RELEASE_TEXTURE: usize = 0x04FB_0380;
/// `(bytes)` -> memory of the game's
const ALLOCATE: usize = 0x04F9_7130;
/// `(memory)`: a dictionary of pictures there
const MAKE_DICTIONARY: usize = 0x01D5_A370;
/// `(dictionary, hash, texture)` -> bool
const ADD_TEXTURE: usize = 0x05C0_61F0;
/// `(&store, &slot, key, dictionary)`
const REGISTER: usize = 0x01D5_A3E0;
const NO_SLOT: u32 = 0x3F_FFFF;

const CALLS: [Site; 7] = [
    Site { name: "KEY_EXISTS", rva: KEY_EXISTS, bytes: &[0x44, 0x8B, 0x91, 0x98, 0, 0, 0, 0x49, 0x89, 0xD0, 0x48, 0x89, 0xD0, 0x31, 0xD2] },
    Site { name: "CREATE_TEXTURE", rva: CREATE_TEXTURE, bytes: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x68] },
    Site { name: "RELEASE_TEXTURE", rva: RELEASE_TEXTURE, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x66, 0xB8, 0xFF, 0xFF, 0x66, 0xF0, 0x0F, 0xC1, 0x41, 0x46] },
    Site { name: "ALLOCATE", rva: ALLOCATE, bytes: &[0xBA, 0x10, 0, 0, 0, 0xE9] },
    Site { name: "MAKE_DICTIONARY", rva: MAKE_DICTIONARY, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0xE8] },
    Site { name: "ADD_TEXTURE", rva: ADD_TEXTURE, bytes: &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x89, 0xCF, 0x89, 0x54, 0x24, 0x24] },
    Site { name: "REGISTER", rva: REGISTER, bytes: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCF, 0x48, 0x8B, 0x09] },
];
/// Where the game searches the list and uses a record: what a record is, by these.
const USES: [Site; 7] = [
    Site { name: "the search", rva: 0x01CC_3750, bytes: &[0x56, 0x0F, 0xB7, 0x15, 0x78, 0x72, 0xCD, 0x07, 0x48, 0x85, 0xD2, 0x74, 0x51, 0x4C, 0x8B, 0x05, 0x64, 0x72, 0xCD, 0x07] },
    Site { name: "a record's size", rva: 0x00EE_35BC, bytes: &[0xBA, 0x70, 0, 0, 0] },
    Site { name: "the setter", rva: 0x0130_17B8, bytes: &[0x89, 0x51, 0x40, 0x89, 0xD1, 0xE8, 0x8E, 0x1F, 0x9C, 0, 0x48, 0x89, 0x46, 0x20] },
    Site { name: "a record's picture", rva: 0x0151_7C68, bytes: &[0x44, 0x8B, 0x46, 0x40, 0x48, 0x8B, 0x56, 0x08] },
    Site { name: "a record's plate", rva: 0x0062_33B8, bytes: &[0x44, 0x8B, 0x7B, 0x54, 0x44, 0x89, 0xF9, 0xE8, 0x8C, 0x03, 0x6A, 0x01] },
    Site { name: "a record's second part", rva: 0x02A5_E200, bytes: &[0x45, 0x8B, 0x67, 0x5C, 0x4C, 0x89, 0xC3, 0x45, 0x85, 0xE4] },
    Site { name: "its second part's plate", rva: 0x02A5_E261, bytes: &[0x41, 0x8B, 0x6E, 0x54, 0x89, 0xE9, 0xE8, 0xE4, 0x54, 0x26, 0xFF] },
];

/// Whose record ours is made from: the game's safehouse.
const MODEL: u32 = 0x9386_A142;
/// In a record: the picture's key, its texture's hash, the plate behind it (0: none), and the
/// sprite that is drawn with it.
const PICTURE: usize = 0x08;
const TEXTURE: usize = 0x40;
pub(crate) const PLATE: usize = 0x54;
const SECOND: usize = 0x5C;

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Entry {
    hash: u32,
    pad: u32,
    record: u64,
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Record([u8; 0x70]);

impl Record {
    fn u32_at(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]])
    }

    /// The same with our picture, no plate, and that second part.
    fn with(mut self, second: u32) -> Record {
        self.0[PICTURE..][..8].copy_from_slice(&KEY.to_le_bytes());
        self.0[TEXTURE..][..4].copy_from_slice(&joaat("", NAME).to_le_bytes());
        self.0[PLATE..][..4].fill(0);
        self.0[SECOND..][..4].copy_from_slice(&second.to_le_bytes());
        self
    }
}

const NAME: &str = "seventh_yasmani";
/// Ours in the store: the game's are hashes of their names.
const KEY: u64 = 0x7E5E_A501_0000_0059;
const SIDE: usize = 64;
const PINK: [f32; 3] = [255.0, 79.0, 163.0];
const RIM: [f32; 3] = [20.0, 20.0, 26.0];

/// The disc with its Y, four bytes a pixel.
fn draw() -> Vec<u8> {
    let mid = SIDE as f32 / 2.0;
    let arms = [([mid, 33.5], [mid, 48.0]), ([mid, 33.5], [20.5, 17.5]), ([mid, 33.5], [43.5, 17.5])];
    let from = |p: [f32; 2], (a, b): ([f32; 2], [f32; 2])| {
        let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((d[0] * q[0] + d[1] * q[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
        (q[0] - d[0] * t).hypot(q[1] - d[1] * t)
    };
    let mut out = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let off = (p[0] - mid).hypot(p[1] - mid);
            let within = |r: f32| (r - off + 0.5).clamp(0.0, 1.0);
            let ink = arms.iter().map(|a| (3.9 - from(p, *a) + 0.5).clamp(0.0, 1.0)).fold(0.0, f32::max);
            for c in 0..3 {
                let disc = RIM[c] + (PINK[c] - RIM[c]) * within(28.0);
                out.push((disc + (255.0 - disc) * ink).round() as u8);
            }
            out.push((within(31.0) * 255.0).round() as u8);
        }
    }
    out
}

/// What the game's texture call reads.
#[repr(C)]
struct Desc {
    size: [u16; 2],
    mips: u16,
    one: u8,
    format: u8,
    rest: [u8; 8],
}

#[repr(C)]
struct Source {
    pixels: *const u8,
    size: u64,
    rest: [u64; 3],
}

fn called(base: usize, rva: usize, args: &[u64]) -> Result<u64, &'static str> {
    (if args.len() > 6 { guarded_10(base, rva, args) } else { guarded(base, rva, args) }).ok_or("a call faulted")
}

/// Our picture, in the store: there already, or put there.
fn put_picture(base: usize) -> Result<(), &'static str> {
    let _held = Held::take(base).ok_or("no lock")?;
    let store = (base + STORE) as u64;
    if called(base, KEY_EXISTS, &[store, KEY])? & 1 != 0 {
        return Ok(());
    }
    let pixels = draw();
    // DXGI_FORMAT_R8G8B8A8_UNORM.
    let desc = Desc { size: [SIDE as u16; 2], mips: 1, one: 1, format: 0x1C, rest: [0xFF, 0, 1, 0, 0, 0, 0, 0] };
    let source = Source { pixels: pixels.as_ptr(), size: pixels.len() as u64, rest: [0; 3] };
    let mut extra = [0u64; 6];
    let args = [0, &raw const desc as u64, 0, 2, &raw const source as u64, 8, 0, extra.as_mut_ptr() as u64, 0, 0];
    let texture = called(base, CREATE_TEXTURE, &args)?;
    if texture == 0 {
        return Err("the game made no texture");
    }
    let dictionary = called(base, ALLOCATE, &[0x40])?;
    if dictionary == 0 {
        called(base, RELEASE_TEXTURE, &[texture])?;
        return Err("no memory");
    }
    called(base, MAKE_DICTIONARY, &[dictionary])?;
    if called(base, ADD_TEXTURE, &[dictionary, joaat("", NAME) as u64, texture])? & 1 == 0 {
        called(base, RELEASE_TEXTURE, &[texture])?;
        return Err("the dictionary took no texture");
    }
    let (mut at, mut slot) = (store, NO_SLOT);
    called(base, REGISTER, &[&raw mut at as u64, &raw mut slot as u64, KEY, dictionary])?;
    if slot == NO_SLOT { Err("no room in the store") } else { Ok(()) }
}

fn table(base: usize) -> Option<(usize, u32, Vec<Entry>)> {
    let list = read::<usize>(base + LIST).filter(|&l| l != 0)?;
    let counts = read::<u32>(base + LIST + 8)?;
    let all: Option<Vec<Entry>> = (0..(counts & 0xFFFF) as usize).map(|i| read::<[u64; 2]>(list + i * 16)).map(|e| e.map(|[h, record]| Entry { hash: h as u32, pad: 0, record })).collect();
    Some((list, counts, all?)).filter(|t| !t.2.is_empty())
}

/// The list with two records more, in its order, and the hash of the first of them.
fn longer(all: &[Entry], more: [u64; 2]) -> Result<(Vec<Entry>, u32), &'static str> {
    let last = all.last().ok_or("the list is empty")?.hash;
    if !all.is_sorted_by(|a, b| a.hash < b.hash) || last > u32::MAX - 2 || all.len() > usize::from(u16::MAX) - 2 {
        return Err("the list is not as expected");
    }
    let ours = [1, 2].map(|i| Entry { hash: last + i, pad: 0, record: more[i as usize - 1] });
    Ok((all.iter().copied().chain(ours).collect(), last + 1))
}

fn find(all: &[Entry], hash: u32) -> Option<Record> {
    let i = all.binary_search_by_key(&hash, |e| e.hash).ok()?;
    let words = read::<[u64; 14]>(all[i].record as usize)?;
    let mut r = Record([0; 0x70]);
    r.0.as_chunks_mut::<8>().0.iter_mut().zip(words).for_each(|(b, w)| *b = w.to_le_bytes());
    Some(r)
}

fn add_sprite(base: usize) -> Result<u32, &'static str> {
    let (_, counts, all) = table(base).ok_or("the list is not readable")?;
    let first = find(&all, MODEL).ok_or("no record to go by")?;
    let second = find(&all, first.u32_at(SECOND)).ok_or("no second record to go by")?;
    // The second of ours is the one after the first.
    let hash = longer(&all, [0; 2])?.1;
    let records: &'static [Record; 2] = Box::leak(Box::new([first.with(hash + 1), second.with(second.u32_at(SECOND))]));
    let (list, hash) = longer(&all, records.each_ref().map(|r| std::ptr::from_ref(r) as u64))?;
    let counts = counts & 0xFFFF_0000 | list.len() as u32;
    let list = Vec::leak(list).as_ptr() as u64;
    // The place first: a search going on reads the count before it, and finds the same either way.
    // SAFETY: guarded; the list's head, which the search compared above reads.
    if unsafe { larp_online_write_u64((base + LIST) as *mut u64, list) } != 0 || !write_u32(base + LIST + 8, counts) {
        return Err("the list could not be changed");
    }
    Ok(hash)
}

/// How often it is made again, should the game have gone back to its own list.
const TIMES: u8 = 3;
/// Looks at a store that is not built yet.
const WAITS: u16 = 900;

#[derive(Debug)]
pub(crate) struct Letter {
    hash: Option<u32>,
    times: u8,
    waits: u16,
}

impl Default for Letter {
    fn default() -> Letter {
        Letter { hash: None, times: TIMES, waits: WAITS }
    }
}

impl Letter {
    /// Whether the store may still be built: to be asked again in the next frame.
    pub(crate) fn waits(&mut self, base: usize) -> bool {
        let waits = self.hash.is_none() && self.times > 0 && self.waits > 0 && base != 0 && read::<usize>(base + STORE) != Some(base + STORE_IS);
        self.waits -= u16::from(waits);
        waits
    }

    /// The sprite to give an icon, on a game script thread; `None`: there is none.
    pub(crate) fn sprite(&mut self, base: usize) -> Option<u32> {
        if base == 0 {
            return None;
        }
        if let Some(h) = self.hash
            && table(base).is_some_and(|t| t.2.binary_search_by_key(&h, |e| e.hash).is_ok())
        {
            return Some(h);
        }
        self.times = self.times.checked_sub(1)?;
        match make(base) {
            Ok(hash) => {
                tracing::info!("online: the letter is an icon of the map: {hash:08x}");
                self.hash = Some(hash);
            }
            Err(why) => {
                tracing::warn!("online: no letter on the map, one of the game's icons instead: {why}");
                (self.hash, self.times) = (None, 0);
            }
        }
        self.hash
    }
}

fn make(base: usize) -> Result<u32, &'static str> {
    let calls = CALLS.iter().find(|s| !same(base + s.rva, s.bytes) && !taken_over(base, s.rva, s.bytes));
    if let Some(s) = calls.or_else(|| USES.iter().find(|s| !same(base + s.rva, s.bytes))) {
        tracing::info!("online: {} is not what build 1.0.2.1 has there", s.name);
        return Err("another build");
    }
    if read::<usize>(base + STORE) != Some(base + STORE_IS) {
        return Err("the store of pictures is not built");
    }
    put_picture(base)?;
    add_sprite(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disc_is_pink_with_a_white_y_and_clear_around() {
        let all = draw();
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&all[(y * SIDE + x) * 4..][..4]).unwrap();
        assert_eq!(all.len(), SIDE * SIDE * 4);
        for (x, y) in [(32, 33), (32, 46), (21, 18), (42, 18)] {
            assert_eq!(at(x, y), [255; 4], "the letter at {x}, {y}");
        }
        for (x, y) in [(32, 16), (16, 40), (48, 40)] {
            assert_eq!(at(x, y), [255, 79, 163, 255], "the disc at {x}, {y}");
        }
        assert!([(0, 0), (63, 0), (0, 63), (63, 63)].iter().all(|&(x, y)| at(x, y)[3] == 0));
        assert!(at(32, 2)[3] == 255, "up to its rim");
        // The same left and right.
        assert!((0..64).all(|y| (0..32).all(|x| at(x, y) == at(63 - x, y))));
    }

    #[test]
    fn ours_are_at_the_end_of_the_list_and_the_games_stay() {
        let all: Vec<Entry> = [5, 9, 70].map(|hash| Entry { hash, pad: 0, record: u64::from(hash) * 16 }).to_vec();
        let (list, hash) = longer(&all, [111, 222]).unwrap();
        assert!(hash == 71 && list[..3] == all && list[3..] == [Entry { hash: 71, pad: 0, record: 111 }, Entry { hash: 72, pad: 0, record: 222 }]);
        assert!(longer(&[], [0; 2]).is_err() && longer(&[all[1], all[0]], [0; 2]).is_err());
        assert!(longer(&[Entry { hash: u32::MAX - 1, pad: 0, record: 0 }], [0; 2]).is_err(), "no room above");
    }

    #[test]
    fn a_record_of_ours_keeps_the_rest_of_the_one_it_is_made_from() {
        let was = Record([7; 0x70]);
        let is = was.with(0x1234);
        assert_eq!((is.u32_at(PLATE), is.u32_at(SECOND), is.u32_at(TEXTURE)), (0, 0x1234, joaat("", NAME)));
        assert_eq!(is.0[PICTURE..][..8], KEY.to_le_bytes());
        assert_eq!((0..0x70).filter(|&i| is.0[i] != 7).count(), 20);
        assert_eq!(size_of::<Desc>(), 16);
    }

    #[test]
    fn another_build_has_no_letter_and_is_not_asked_twice() {
        let image = vec![0u8; 64];
        let mut l = Letter::default();
        assert!(l.sprite(image.as_ptr() as usize).is_none() && l.times == 0);
        assert!(!l.waits(image.as_ptr() as usize) && Letter::default().sprite(0).is_none());
        let mut l = Letter::default();
        assert_eq!((0..2_000).filter(|_| l.waits(image.as_ptr() as usize)).count(), usize::from(WAITS));
    }
}
