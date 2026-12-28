//! What a character owns: the weapons with their rounds, and what else the game counts in the
//! inventory. The game says all of it at each change (KIND_THINGS), the server keeps it and gives
//! it back at each arrival (KIND_THINGS_SAYS). Both hold it to the same bounds ([`Things::fair`]).
//!
//! `weapons.tsv` has the weapons there are, by the names of Menyoo DX12 (MIT:
//! LICENSE-WARDROBE.txt beside this crate), without what animals and vehicles fight with.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::roster::{take, take_i64, take_u32};

const VERSION: u8 = 1;
const LIST: u8 = 0;
const KEPT: u8 = 1;
/// A weapon that takes no rounds, on the wire.
const NONE: u16 = u16::MAX;

pub const MOST_WEAPONS: usize = 40;
pub const MOST_ROUNDS: u16 = 9_999;
/// Kinds of other things, and how many of one.
pub const MOST_STACKS: usize = 60;
pub const MOST_OF_ONE: u32 = 9_999;
/// The money is kept apart ([`crate::roster::Ask::Money`]): never one of these.
pub const CASH: u32 = 0x7C40_7083;

/// Something the game counts, and the place in the inventory it was in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack {
    pub slot: u32,
    pub n: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Things {
    /// With the rounds there are for each; None: it takes none.
    pub weapons: BTreeMap<u32, Option<u16>>,
    pub stacks: BTreeMap<u32, Stack>,
}

/// KIND_THINGS, from the game: all that a character has now.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub number: u32,
    pub character: i64,
    pub things: Things,
}

/// KIND_THINGS_SAYS, from the server.
#[derive(Debug, Clone, PartialEq)]
pub enum Says {
    /// What the character that comes into the world owns.
    Has { character: i64, things: Things },
    /// Whether that report is kept; if not, it is to be sent again.
    Kept { number: u32, ok: bool },
}

fn names() -> &'static BTreeMap<u32, &'static str> {
    static NAMES: OnceLock<BTreeMap<u32, &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let line = |l: &'static str| l.split_once('\t').map(|(hash, name)| (u32::from_str_radix(hash, 16).unwrap(), name));
        include_str!("weapons.tsv").lines().filter_map(line).collect()
    })
}

/// The name of a weapon a player may have; None: not one.
pub fn weapon(hash: u32) -> Option<&'static str> {
    names().get(&hash).copied()
}

pub fn weapons() -> impl Iterator<Item = u32> {
    names().keys().copied()
}

fn take_u16(b: &mut &[u8]) -> Option<u16> {
    Some(u16::from_le_bytes(take(b, 2)?.try_into().ok()?))
}

impl Things {
    pub fn is_empty(&self) -> bool {
        self.weapons.is_empty() && self.stacks.is_empty()
    }

    /// What may be kept of it: known weapons, no money, no more than the bounds.
    pub fn fair(&self) -> Things {
        let weapons = self.weapons.iter().filter(|w| weapon(*w.0).is_some());
        let stacks = self.stacks.iter().filter(|(item, s)| **item != 0 && **item != CASH && weapon(**item).is_none() && s.n > 0);
        Things {
            weapons: weapons.take(MOST_WEAPONS).map(|(&w, r)| (w, r.map(|n| n.min(MOST_ROUNDS)))).collect(),
            stacks: stacks.take(MOST_STACKS).map(|(&i, s)| (i, Stack { n: s.n.min(MOST_OF_ONE), ..*s })).collect(),
        }
    }

    fn write(&self, v: &mut Vec<u8>) {
        v.push(self.weapons.len().min(MOST_WEAPONS) as u8);
        for (weapon, rounds) in self.weapons.iter().take(MOST_WEAPONS) {
            v.extend_from_slice(&weapon.to_le_bytes());
            v.extend_from_slice(&rounds.map_or(NONE, |n| n.min(MOST_ROUNDS)).to_le_bytes());
        }
        v.push(self.stacks.len().min(MOST_STACKS) as u8);
        for (item, s) in self.stacks.iter().take(MOST_STACKS) {
            for part in [*item, s.slot, s.n] {
                v.extend_from_slice(&part.to_le_bytes());
            }
        }
    }

    /// None for more than the bounds, or anything twice.
    fn read(b: &mut &[u8]) -> Option<Things> {
        let mut t = Things::default();
        let mut seen = BTreeSet::new();
        let n = take(b, 1)?[0] as usize;
        for _ in 0..n {
            let (weapon, rounds) = (take_u32(b)?, take_u16(b)?);
            t.weapons.insert(weapon, (rounds != NONE).then_some(rounds));
            seen.insert(weapon);
        }
        let m = take(b, 1)?[0] as usize;
        for _ in 0..m {
            let item = take_u32(b)?;
            t.stacks.insert(item, Stack { slot: take_u32(b)?, n: take_u32(b)? });
            seen.insert(item);
        }
        (n <= MOST_WEAPONS && m <= MOST_STACKS && seen.len() == n + m).then_some(t)
    }
}

impl Report {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = vec![VERSION];
        v.extend_from_slice(&self.number.to_le_bytes());
        v.extend_from_slice(&self.character.to_le_bytes());
        self.things.write(&mut v);
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Report> {
        if take(&mut b, 1)?[0] != VERSION {
            return None;
        }
        let report = Report { number: take_u32(&mut b)?, character: take_i64(&mut b)?, things: Things::read(&mut b)? };
        b.is_empty().then_some(report)
    }
}

impl Says {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = vec![VERSION];
        match self {
            Says::Has { character, things } => {
                v.push(LIST);
                v.extend_from_slice(&character.to_le_bytes());
                things.write(&mut v);
            }
            Says::Kept { number, ok } => {
                v.push(KEPT);
                v.extend_from_slice(&number.to_le_bytes());
                v.push(*ok as u8);
            }
        }
        v
    }

    pub fn decode(mut b: &[u8]) -> Option<Says> {
        if take(&mut b, 1)?[0] != VERSION {
            return None;
        }
        let says = match take(&mut b, 1)?[0] {
            LIST => Says::Has { character: take_i64(&mut b)?, things: Things::read(&mut b)? },
            KEPT => Says::Kept { number: take_u32(&mut b)?, ok: take(&mut b, 1)?[0] != 0 },
            _ => return None,
        };
        b.is_empty().then_some(says)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PISTOL: u32 = 0x362C_337E;
    const BAT: u32 = 0x29E4_8687;

    fn some() -> Things {
        Things {
            weapons: [(PISTOL, Some(48)), (BAT, None)].into(),
            stacks: [(0xABCD, Stack { slot: 7, n: 2 })].into(),
        }
    }

    #[test]
    fn what_a_character_owns_comes_back() {
        let r = Report { number: 9, character: 4, things: some() };
        assert_eq!(Report::decode(&r.encode()), Some(r.clone()));
        for s in [Says::Has { character: 4, things: some() }, Says::Has { character: 1, things: Things::default() }, Says::Kept { number: 9, ok: false }] {
            assert_eq!(Says::decode(&s.encode()), Some(s));
        }
        let b = r.encode();
        assert_eq!(Report::decode(&b[..b.len() - 1]), None);
        assert_eq!(Report::decode(&[&b[..], &[0]].concat()), None);
        assert_eq!(Report::decode(&[&[2], &b[1..]].concat()), None, "another version");
    }

    #[test]
    fn it_is_held_to_its_bounds() {
        assert_eq!(some().fair(), some());
        let mut t = some();
        t.weapons.insert(0x5595_784F, None); // bare hands
        t.weapons.insert(PISTOL, Some(60_000));
        t.stacks.insert(CASH, Stack { slot: 0, n: 5_000 });
        t.stacks.insert(5, Stack { slot: 0, n: 0 });
        t.stacks.insert(0xABCD, Stack { slot: 7, n: u32::MAX });
        let f = t.fair();
        assert_eq!(f.weapons, [(PISTOL, Some(MOST_ROUNDS)), (BAT, None)].into());
        assert_eq!(f.stacks, [(0xABCD, Stack { slot: 7, n: MOST_OF_ONE })].into());

        let full = Things {
            weapons: weapons().map(|w| (w, Some(1))).collect(),
            stacks: (1..500).map(|i| (i, Stack { slot: 0, n: 1 })).collect(),
        };
        assert!(full.weapons.len() > MOST_WEAPONS);
        let f = full.fair();
        assert_eq!((f.weapons.len(), f.stacks.len()), (MOST_WEAPONS, MOST_STACKS));
        let r = Report { number: 1, character: 1, things: f };
        assert!(r.encode().len() < 1_200, "{}", r.encode().len());
        assert_eq!(Report::decode(&r.encode()), Some(r));
    }

    #[test]
    fn a_list_too_long_or_with_something_twice_is_none() {
        let mut b = Report { number: 1, character: 1, things: Things::default() }.encode();
        let at = b.len() - 2;
        b[at] = 2;
        let twice = [&b[..at + 1], &[1, 0, 0, 0, 5, 0, 1, 0, 0, 0, 5, 0], &[0]].concat();
        assert_eq!(Report::decode(&twice), None);
        let many: Vec<u8> = (0..41u32).flat_map(|i| [&i.to_le_bytes()[..], &[0, 0]].concat()).collect();
        b[at] = 41;
        assert_eq!(Report::decode(&[&b[..at + 1], &many, &[0]].concat()), None);
    }

    #[test]
    fn the_weapons_are_those_of_people() {
        assert_eq!(weapon(PISTOL), Some("Girardi ES9"));
        assert!(weapon(0x3657_0765).is_none() && weapons().count() > 100);
    }
}
