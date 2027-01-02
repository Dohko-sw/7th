//! What can be robbed: the jewellers, the banks and the pawnbrokers of the map. How that is done is
//! the game's own: its glass, its tills and its safes. What it gives there goes in the bag the
//! character bought, which the server alone keeps and counts (`online/server/src/core/rob.rs`);
//! without one nothing is taken. See `docs/online-loot.md`.

use serde::{Deserialize, Serialize};

use crate::loot::{Load, Loot, Tool, ROB};

/// Where they are. The game's map has them from here (`crates/larp-online/src/atlas_places.rs`, which
/// says where they come from), so that both have the same ones.
pub const BANKS: [[f32; 3]; 18] = [
    [-1393.4, 2803.2, 10.8], [-941.9, -1102.5, 2.6], [1796.4, 506.7, 3.8], [1679.4, 56.9, 3.3],
    [1500.1, 1811.5, 6.1], [-722.3, -176.6, 5.1], [-1264.0, -1696.2, 4.1], [-1726.9, -487.6, 4.7],
    [-2687.9, -6150.7, 5.0], [-6933.6, 269.8, 15.0], [-1135.6, -1449.5, 118.4], [-585.5, -309.9, 3.4],
    [-1318.9, -1800.3, 4.1], [1654.7, 32.3, 3.3], [1744.5, 1316.8, 4.0], [1409.9, 354.3, 3.8],
    [-347.1, 1616.1, 3.1], [-940.0, -1250.2, 8.0],
];
pub const JEWELLERS: [[f32; 3]; 15] = [
    [-304.3, 93.2, 4.3], [1658.7, 1340.8, 3.2], [-1222.4, 2896.3, 11.4], [1536.5, 2091.5, 6.5],
    [-2790.8, 4568.6, 25.0], [-622.1, -182.7, 4.8], [-1761.6, -2210.5, 5.5], [-202.1, 4058.3, 6.8],
    [1566.8, 228.9, 9.1], [-680.4, -100.3, 4.8], [-333.5, 2254.9, 3.2], [-132.5, 3963.2, 6.8],
    [-4880.7, -3426.8, 3.0], [-6860.0, 228.9, 14.0], [-1215.5, -1715.0, 4.1],
];
pub const PAWNS: [[f32; 3]; 12] = [
    [-6367.5, 3847.2, 17.9], [1770.0, 1020.0, 4.8], [-1194.6, 706.6, 4.4], [-769.6, 901.5, 12.0],
    [-1661.8, -2082.9, 5.2], [-2549.7, -3622.1, 9.3], [-629.3, 1657.0, 5.6], [-1452.0, -599.2, 3.4],
    [-673.7, 1166.4, 4.4], [-1160.8, 1109.4, 5.5], [-1125.1, 1315.3, 5.7], [-6421.3, 3061.4, 5.8],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shop {
    Bank,
    Jeweller,
    Pawn,
}

impl Shop {
    /// All that can be taken there, in dollars at the fence's, by everyone together until the place
    /// is whole again: each game has its own glass and its own money there, and the same jewel
    /// taken in two games is not to be paid without end.
    pub const fn most(self) -> i64 {
        match self {
            Shop::Bank => 60_000,
            Shop::Jeweller => 30_000,
            Shop::Pawn => 25_000,
        }
    }
}

/// The same for one character, anywhere else: a grocer's till, a gang's stock.
pub const MOST_ELSEWHERE: i64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub id: u16,
    pub shop: Shop,
    pub at: [f32; 3],
}

pub fn places() -> impl Iterator<Item = Place> {
    let of = |shop: Shop, first: u16, at: &'static [[f32; 3]]| at.iter().enumerate().map(move |(i, &at)| Place { id: first + i as u16, shop, at });
    of(Shop::Bank, 0, &BANKS).chain(of(Shop::Jeweller, 18, &JEWELLERS)).chain(of(Shop::Pawn, 33, &PAWNS))
}

/// The nearest of them within so many metres.
pub fn nearest(pos: [f32; 3], within: f32) -> Option<Place> {
    places().filter(|p| (p.at[2] - pos[2]).abs() <= HIGH_M && flat(p.at, pos) <= within).min_by(|a, b| flat(a.at, pos).total_cmp(&flat(b.at, pos)))
}

pub fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Higher or lower than this, one is somewhere else.
pub const HIGH_M: f32 = 12.0;
/// What is told from this near to a place comes from there: one may be running out already.
pub const AROUND_M: f32 = 60.0;
/// What the game counts at once of a thing is never more pieces than this: it weighs some of them
/// where we count bundles.
const AT_ONCE: i64 = 10;

/// What a thing the game gave is to us. Those we do not know are what the place has, and so are the
/// late kinds: a game from before them is told what it was given.
pub fn known(item: u32) -> Option<Loot> {
    Loot::ALL.into_iter().find(|l| !l.is_late() && l.info().item != 0 && l.info().item == item)
}

pub fn load_of(items: &[(u32, i64)], shop: Option<Shop>) -> Load {
    let mut load = Load::default();
    for &(item, n) in items.iter().filter(|i| i.1 > 0) {
        let other = if shop == Some(Shop::Bank) { Loot::Bills } else { Loot::Jewel };
        load.add(known(item).unwrap_or(other), n.min(AT_ONCE) as u32);
    }
    load
}

/// As much of it as is worth no more than `dollars`, the dearest first.
pub fn worth(load: &Load, mut dollars: i64) -> Load {
    let mut kinds: Vec<(Loot, u32)> = load.0.iter().map(|(l, n)| (*l, *n)).collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.0.info().price));
    let mut out = Load::default();
    for (what, n) in kinds {
        let price = what.info().price;
        let n = i64::from(n).min(dollars.max(0) / price);
        dollars -= n * price;
        out.add(what, n as u32);
    }
    out
}

// ---- between the games and the server ----------------------------------------------------------

/// The numbers of what the game asks: so many after this one.
pub const SAYS: u32 = ROB;
pub const ASKS: u32 = 0xFFFF;

/// [`Take`]: what the game just gave; answers [`Did`] with what went in the bag.
pub const TAKE: &str = "rob.take";

/// Kinds of things told at once.
pub const MOST_KINDS: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Take {
    /// The game's own name for a thing, and how many more of it there are.
    pub items: Vec<(u32, i64)>,
}

/// Work with one's hands: it begins, lasts, and is done. Interrupted, nothing is said.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "on")]
pub enum Work {
    /// The locked boot of a vehicle, and a vehicle to be taken without its alarm; `net` is 0 for one
    /// only this game has.
    Boot { net: u16 },
    Car { net: u16 },
}

/// [`Work`]; both answer [`Did`].
pub const BEGIN: &str = "rob.begin";
pub const END: &str = "rob.end";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Did {
    /// What went in the bag.
    #[serde(default)]
    pub load: Load,
    /// It is open now.
    #[serde(default)]
    pub opened: bool,
}

/// In front of a refusal that is to be shown as it is.
pub const WHY: &str = "rob: ";
pub const NO_BAG: &str = "Il te faut un sac pour prendre le butin";
pub const FULL: &str = "Ton sac est plein : vide-le dans un coffre de véhicule";

impl Work {
    pub const fn needs(self) -> Tool {
        match self {
            Work::Boot { .. } => Tool::Crowbar,
            Work::Car { .. } => Tool::KeyCloner,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_its_number() {
        assert!(places().enumerate().all(|(i, p)| p.id as usize == i));
        assert_eq!(places().count(), 45);
        assert!(places().all(|p| nearest(p.at, 1.0) == Some(p)));
        assert!(nearest([0.0, 0.0, 0.0], 50.0).is_none());
    }

    #[test]
    fn what_the_game_gives_is_loot_of_ours() {
        let bills = Loot::Bills.info().item;
        let of = |shop| load_of(&[(bills, 2), (0xDEAD_BEEF, 1), (7, 0)], shop);
        assert_eq!(of(Some(Shop::Jeweller)), Load([(Loot::Bills, 2), (Loot::Jewel, 1)].into()));
        assert_eq!(of(Some(Shop::Bank)), Load([(Loot::Bills, 3)].into()));
        assert_eq!(load_of(&[(Loot::Coke.info().item, 400)], None).n(Loot::Coke), 10, "counted by weight there");
        assert!(known(0).is_none(), "a jewel has no name we know");
    }

    #[test]
    fn a_place_has_no_more_than_it_is_worth() {
        let load = Load([(Loot::Bills, 4), (Loot::Gold, 2)].into());
        assert_eq!(worth(&load, 100_000), load);
        assert_eq!(worth(&load, 17_000), Load([(Loot::Bills, 2), (Loot::Gold, 1)].into()));
        assert!(worth(&load, 800).is_empty() && worth(&load, -5).is_empty());
    }

    #[test]
    fn what_is_asked_reads_as_it_was_written() {
        for w in [Work::Boot { net: 9 }, Work::Car { net: 0 }] {
            assert_eq!(serde_json::from_str::<Work>(&serde_json::to_string(&w).unwrap()).unwrap(), w);
        }
        let t = Take { items: vec![(u32::MAX, 3)] };
        assert_eq!(serde_json::from_str::<Take>(&serde_json::to_string(&t).unwrap()).unwrap(), t);
        assert_eq!(serde_json::from_str::<Did>("{}").unwrap(), Did::default());
    }
}
