//! What the character editor offers: the people to be, and the pieces to wear. The server holds
//! the same list and accepts nothing else. Made by tools/online/wardrobe.py from the lists of
//! Menyoo DX12 and Kerosene (MIT: LICENSE-WARDROBE.txt beside this crate).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::look::{SLOTS, listed};

/// The story's two leads: nobody may be one of them, they are met in the world. Their bodies still
/// serve to show clothes.
pub const LUCIA: u64 = 0x6B13_B6B4_3F95_9856;
pub const JASON: u64 = 0xFBF1_DAE4_1545_B75D;
/// A woman and a man of the crowd: who one is until one chooses, and who takes the place of somebody
/// that may not be chosen. Their heads go on each other's necks, for putting faces on bodies, which is
/// paused.
pub const WOMAN: u64 = 0x359C_45C3_DC9C_9E9C;
pub const MAN: u64 = 0x6F4A_92E7_7592_F563;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    pub model: u64,
    pub man: bool,
    pub name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub item: u32,
    pub slot: u8,
    /// Whose body it is made for; None: both.
    pub man: Option<bool>,
    pub name: &'static str,
}

impl Piece {
    pub fn fits(&self, man: bool) -> bool {
        self.man.is_none_or(|m| m == man)
    }
}

struct Lists {
    people: Vec<Person>,
    models: HashMap<u64, usize>,
    pieces: Vec<Piece>,
    items: HashMap<u32, usize>,
    slots: [Vec<u16>; SLOTS],
}

fn sex(s: &str) -> Option<bool> {
    match s {
        "M" => Some(true),
        "F" => Some(false),
        _ => None,
    }
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| {
        let fields = |line: &'static str| line.split('\t').collect::<Vec<&'static str>>();
        let people: Vec<Person> = include_str!("people.tsv")
            .lines()
            .map(fields)
            .map(|f| Person { model: u64::from_str_radix(f[0], 16).unwrap(), man: f[1] == "M", name: f[2] })
            .collect();
        let pieces: Vec<Piece> = include_str!("wardrobe.tsv")
            .lines()
            .map(fields)
            .map(|f| Piece {
                item: u32::from_str_radix(f[0], 16).unwrap(),
                slot: f[1].parse().unwrap(),
                man: sex(f[2]),
                name: f[3],
            })
            .collect();
        let mut slots: [Vec<u16>; SLOTS] = Default::default();
        for (i, p) in pieces.iter().enumerate() {
            slots[p.slot as usize].push(i as u16);
        }
        Lists {
            models: people.iter().enumerate().map(|(i, p)| (p.model, i)).collect(),
            items: pieces.iter().enumerate().map(|(i, p)| (p.item, i)).collect(),
            people,
            pieces,
            slots,
        }
    })
}

/// The women or the men, in the editor's order.
pub fn people(man: bool) -> impl Iterator<Item = &'static Person> {
    lists().people.iter().filter(move |p| p.man == man)
}

pub fn person(model: u64) -> Option<&'static Person> {
    let l = lists();
    l.models.get(&model).map(|&i| &l.people[i])
}

/// What a slot offers to a woman or a man, in the editor's order.
pub fn pieces(slot: u8, man: bool) -> impl Iterator<Item = &'static Piece> {
    let l = lists();
    let of = l.slots.get(listed(slot) as usize).map_or(&[][..], |v| &v[..]);
    of.iter().map(|&i| &l.pieces[i as usize]).filter(move |p| p.fits(man))
}

pub fn piece(item: u32) -> Option<&'static Piece> {
    let l = lists();
    l.items.get(&item).map(|&i| &l.pieces[i])
}

/// The plain underwear of a woman, above and below, and of a man, below: what is under whatever is
/// taken off. The second of each is for a body the first does not go on.
const PLAIN: [[u32; 2]; 3] = [[0x7C21_D194, 0xA9A9_44AF], [0xAFEA_D15F, 0xCFA2_D15F], [0x4F17_7835, 0x8B5C_736E]];

/// What is plain on the upper part of a body, or the lower one. A man's chest needs none.
pub const fn plain(man: bool, upper: bool) -> &'static [u32] {
    match (man, upper) {
        (true, true) => &[],
        (false, true) => &PLAIN[0],
        (false, false) => &PLAIN[1],
        (true, false) => &PLAIN[2],
    }
}

/// What the bags for loot look like on the back, a woman's then a man's, the smallest first.
const SACKS: [[u32; 2]; 3] = [[0x1CB4_EF9C, 0x23A7_D962], [0x00E7_5D4A; 2], [0x02AB_3BFE; 2]];

/// That of a size, from 1 (`seventh_house::loot::Bag`).
pub fn sack(size: u8, man: bool) -> Option<u32> {
    SACKS.get(usize::from(size).checked_sub(1)?).map(|s| s[usize::from(man)])
}

pub fn is_sack(item: u32) -> bool {
    SACKS.iter().flatten().any(|s| *s == item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look;

    #[test]
    fn the_underwear_and_the_sacks_are_in_the_wardrobe() {
        let has = |item: u32, slot: u8, man: bool| piece(item).is_some_and(|p| p.slot == slot && p.fits(man));
        for man in [false, true] {
            let plain: Vec<u32> = [true, false].iter().flat_map(|&upper| plain(man, upper)).copied().collect();
            assert!(plain.iter().all(|&i| has(i, look::UNDERWEAR, man)) && plain.len() == if man { 2 } else { 4 });
            assert!((1..=3).all(|n| sack(n, man).is_some_and(|i| has(i, look::BAG, man) && is_sack(i))));
        }
        assert_eq!((sack(0, true), sack(4, true), is_sack(0)), (None, None, false));
    }

    #[test]
    fn the_lists_read_and_nothing_is_there_twice() {
        let l = lists();
        assert!(l.pieces.len() > 9000 && l.items.len() == l.pieces.len() && !l.items.contains_key(&0));
        assert!(l.people.len() > 300 && l.models.len() == l.people.len());
        assert!(l.pieces.len() < u16::MAX as usize);
        assert_eq!((person(WOMAN).unwrap().man, person(MAN).unwrap().man), (false, true));
        assert!(person(LUCIA).is_none() && person(JASON).is_none(), "they are met, not played");
    }

    #[test]
    fn every_slot_has_something_for_whom_it_is_for() {
        for slot in 0..SLOTS as u8 {
            assert!(slot == look::BEARD || pieces(slot, false).count() > 5, "slot {slot}, women");
            assert!(slot == look::DRESS || pieces(slot, true).count() > 5, "slot {slot}, men");
        }
        assert!(people(true).count() > 100 && people(false).count() > 100);
    }
}
