//! The French names of what a character may own, and what sort of thing each is, for the page to
//! pick a drawing and a filter by. The keys are the game's own.
//!
//! `items.tsv` has the things the game's catalogue gives a name, `weapon_names.tsv` every weapon
//! of `weapons.tsv`. Both are made by `tools/online/names.py` from the lists of Kerosene (MIT:
//! LICENSE-WARDROBE.txt beside this crate).

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named {
    /// Of a weapon: pistol, revolver, smg, rifle, shotgun, sniper, heavy, gun, thrown, blade, blunt
    /// or toy. Of another thing: ammo, food, care, drug, tool, gem, paper, card, hunt, story or
    /// thing.
    pub kind: &'static str,
    pub name: &'static str,
}

type Table = HashMap<u32, Named>;

fn read(all: &'static str) -> Table {
    let line = |l: &'static str| {
        let mut parts = l.split('\t');
        let (hash, kind, name) = (parts.next()?, parts.next()?, parts.next()?);
        Some((u32::from_str_radix(hash, 16).ok()?, Named { kind, name }))
    };
    all.lines().filter_map(line).collect()
}

/// Every weapon, and every other thing, with its name.
pub fn weapons() -> impl Iterator<Item = (u32, Named)> {
    read(include_str!("weapon_names.tsv")).into_iter()
}

pub fn items() -> impl Iterator<Item = (u32, Named)> {
    read(include_str!("items.tsv")).into_iter()
}

/// A weapon ([`crate::things::weapon`]).
pub fn weapon(hash: u32) -> Named {
    static ALL: OnceLock<Table> = OnceLock::new();
    let all = ALL.get_or_init(|| read(include_str!("weapon_names.tsv")));
    all.get(&hash).copied().unwrap_or(Named { kind: "gun", name: "Arme" })
}

/// Another thing of the inventory; None: one the catalogue has no name for.
pub fn item(hash: u32) -> Option<Named> {
    static ALL: OnceLock<Table> = OnceLock::new();
    ALL.get_or_init(|| read(include_str!("items.tsv"))).get(&hash).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::{weapons, CASH};

    #[test]
    fn every_weapon_has_a_name_and_no_other_thing_is_one() {
        for w in weapons() {
            let n = weapon(w);
            assert!(n.name != "Arme" && !n.kind.is_empty(), "{w:08x}");
            assert_eq!(item(w), None, "{w:08x}");
        }
        assert_eq!(weapon(0x29E4_8687), Named { kind: "blunt", name: "Batte de baseball" });
        let lines = include_str!("items.tsv").lines().count();
        assert_eq!((read(include_str!("items.tsv")).len(), lines > 1_600), (lines, true), "none twice");
        assert_eq!(item(0xD280_1C3F), Some(Named { kind: "care", name: "Trousse de soins" }));
        assert_eq!(item(0x743D_4F54).map(|n| n.kind), Some("ammo"));
        assert_eq!((item(CASH), item(7)), (None, None));
    }
}
