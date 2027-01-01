//! What can be robbed with a bag: the jewellers, the banks and the pawnbrokers of the map, what
//! opens each of their spots, and what lies there. The server alone keeps what is left
//! (`online/server/src/core/rob.rs`), the same for all who stand there. The games show it and ask
//! for a handful (`crates/larp-online/src/rob.rs`). See `docs/online-loot.md`.

use serde::{Deserialize, Serialize};

use crate::loot::{fits, Load, Loot, Tool, KG, ROB};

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
/// The banks with a vault, by their place in [`BANKS`]: those a survey of the map found a way into.
pub const LARGE: [usize; 4] = [8, 9, 13, 14];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shop {
    Bank,
    Jeweller,
    Pawn,
}

/// What one takes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// A display case: one blow and its glass is gone.
    Case,
    Till,
    /// The small safe of a pawnbroker's.
    Safe,
    /// The large one of a large bank.
    Vault,
}

impl What {
    pub const fn needs(self) -> Option<Tool> {
        match self {
            What::Case => None,
            What::Till | What::Safe => Some(Tool::Crowbar),
            What::Vault => Some(Tool::Drill),
        }
    }

    pub const fn open_ms(self) -> u64 {
        match self {
            What::Case => 900,
            What::Till => Tool::Crowbar.work_ms(),
            What::Safe => 2 * Tool::Crowbar.work_ms(),
            What::Vault => Tool::Drill.work_ms(),
        }
    }

    /// What holding the key does while it is shut.
    pub const fn opens(self) -> &'static str {
        match self {
            What::Case => "Briser la vitrine",
            What::Till => "Forcer la caisse",
            What::Safe => "Forcer le coffre",
            What::Vault => "Percer le coffre-fort",
        }
    }

    /// What lies there when the place opens; `roll(low, high)` is one number of those, both included.
    pub fn stock(self, roll: &mut impl FnMut(u32, u32) -> u32) -> Load {
        let mut load = Load::default();
        match self {
            What::Case => {
                load.add(Loot::Watch, roll(1, 2));
                load.add(Loot::Jewel, roll(2, 3));
                load.add(Loot::Gem, 1);
            }
            What::Till => load.add(Loot::Bills, roll(3, 5)),
            What::Safe => {
                load.add(Loot::Bills, roll(3, 6));
                load.add(Loot::Watch, roll(1, 3));
                match roll(0, 5) {
                    0 => load.add(Loot::Coke, roll(1, 3)),
                    1 => load.add(Loot::Weed, roll(3, 6)),
                    2 => load.add(Loot::Pills, roll(4, 10)),
                    _ => {}
                }
            }
            What::Vault => {
                load.add(Loot::Bills, roll(110, 150));
                load.add(Loot::Gold, roll(4, 6));
                if roll(0, 2) == 0 {
                    load.add(Loot::Coke, roll(5, 12));
                }
            }
        }
        load
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub id: u16,
    pub shop: Shop,
    pub at: [f32; 3],
    /// A bank with a vault.
    pub large: bool,
}

pub fn places() -> impl Iterator<Item = Place> {
    let of = |shop: Shop, first: u16, at: &'static [[f32; 3]]| {
        at.iter().enumerate().map(move |(i, &at)| Place { id: first + i as u16, shop, at, large: shop == Shop::Bank && LARGE.contains(&i) })
    };
    of(Shop::Bank, 0, &BANKS).chain(of(Shop::Jeweller, 18, &JEWELLERS)).chain(of(Shop::Pawn, 33, &PAWNS))
}

pub fn place(id: u16) -> Option<Place> {
    places().nth(id.into())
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

impl Place {
    pub fn spots(&self) -> &'static [What] {
        use What::*;
        match (self.shop, self.large) {
            (Shop::Jeweller, _) => &[Case; 6],
            (Shop::Bank, false) => &[Till; 4],
            (Shop::Bank, true) => &[Till, Till, Till, Till, Vault],
            (Shop::Pawn, _) => &[Till, Safe],
        }
    }

    /// Where its spots are while no game has measured the place and nobody has put them: around its
    /// middle. x, y, z of the ground and the heading, in radians.
    pub fn points(&self) -> Vec<[f32; 4]> {
        let all = self.spots();
        let around = |(i, what): (usize, &What)| {
            let (turn, far) = (i as f32 * std::f32::consts::TAU / all.len() as f32, if *what == What::Vault { 5.0 } else { 2.6 });
            let (sin, cos) = turn.sin_cos();
            [self.at[0] - sin * far, self.at[1] + cos * far, self.at[2], turn]
        };
        all.iter().enumerate().map(around).collect()
    }
}

/// A spot is at most this far from the middle of its place, whoever puts it there.
pub const AROUND_M: f32 = 30.0;
/// One works at a spot from this near. The server allows a little more: it has one a moment late.
pub const REACH_M: f32 = 1.5;
pub const SLACK_M: f32 = 1.5;

/// One handful: about so much of it, or one piece of what is heavier.
pub const HANDFUL: i64 = 5 * KG;
pub const HANDFUL_MS: u64 = 1_500;

/// What one takes at once of what is left, with so many grams of room.
pub fn handful(left: &Load, room: i64) -> Load {
    let worth = |l: Loot| l.info().price * KG / l.info().grams;
    let Some(best) = left.0.keys().copied().filter(|l| fits(*l, room) > 0).max_by_key(|l| worth(*l)) else { return Load::default() };
    if best.info().grams > HANDFUL {
        return Load([(best, 1)].into());
    }
    left.best(room.min(HANDFUL))
}

/// From the first thing opened, a place can be emptied for so long. It is whole again for everyone
/// `seventh_proto::level::PLACE_AGAIN_MS` after that first one.
pub const OPEN_MS: u64 = 900_000;

// ---- between the games and the server ----------------------------------------------------------

/// The place the player is at, or `null`: said by the server when they come near, and each time
/// something of it changes.
pub const SCENE: u32 = ROB;
/// The numbers of what the game asks: so many after [`ROB`].
pub const ASKS: u32 = 0xFFFF;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub what: What,
    /// As [`Place::points`].
    pub at: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub place: u16,
    pub spots: Vec<Spot>,
    /// What is left of those open, in the same order; `None`: still shut.
    pub left: Vec<Option<Load>>,
    /// What each open one had.
    pub had: Vec<u32>,
    /// It was robbed, and nothing is taken there any more until it is whole again.
    pub closed: bool,
    /// The doors of the map that were picked, by the game's own name for them.
    pub doors: Vec<u64>,
    /// Nobody has put its spots: a game that stands there may say where there is room ([`POINTS`]).
    pub measure: bool,
}

/// Work with one's hands: it begins, lasts, and is done. Interrupted, nothing is said.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "on")]
pub enum Work {
    /// Shut, it is opened; open, a handful is taken.
    Spot { place: u16, spot: u8 },
    /// A locked door of a place.
    Door { place: u16, id: u64, at: [f32; 3] },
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

/// [`Points`]: where a game standing there found room, once; and where an administrator puts one,
/// at their own feet, [`Put`].
pub const POINTS: &str = "rob.points";
pub const PUT: &str = "rob.put";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Points {
    pub place: u16,
    pub at: Vec<[f32; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Put {
    pub place: u16,
    pub spot: u8,
}

/// In front of a refusal that is to be shown as it is.
pub const WHY: &str = "rob: ";

impl Work {
    /// What it takes, when that does not depend on what is there.
    pub const fn needs(self) -> Option<Tool> {
        match self {
            Work::Spot { .. } => None,
            Work::Door { .. } => Some(Tool::SnapGun),
            Work::Boot { .. } => Some(Tool::Crowbar),
            Work::Car { .. } => Some(Tool::KeyCloner),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::{Bag, TRAILER};

    /// The least and the most of everything.
    fn bounds(spots: &[What]) -> [i64; 2] {
        // The last number of a throw is the best but for what is in the safe besides.
        let of = |w: &What, high: bool| {
            w.stock(&mut |a, b| match (w, high) {
                (What::Vault, _) if (a, b) == (0, 2) => if high { 0 } else { 2 },
                (What::Safe, _) if (a, b) == (0, 5) => if high { 0 } else { 5 },
                _ => if high { b } else { a },
            })
        };
        [false, true].map(|high| spots.iter().map(|w| of(w, high).price()).sum())
    }

    #[test]
    fn a_place_is_worth_what_it_should() {
        let of = |shop, large| places().find(|p| p.shop == shop && p.large == large).unwrap().spots();
        assert_eq!(bounds(of(Shop::Jeweller, false)), [16_200, 22_500]);
        assert_eq!(bounds(of(Shop::Bank, false)), [10_800, 18_000]);
        assert_eq!(bounds(&[What::Vault]), [159_000, 246_600]);
        let most = What::Vault.stock(&mut |a, b| if (a, b) == (0, 2) { 0 } else { b });
        assert!(most.grams() > 4 * Bag::Large.room() && most.grams() < TRAILER, "{}", most.grams());
        assert!(bounds(of(Shop::Pawn, false))[1] < 20_000);
    }

    #[test]
    fn every_place_has_its_number_and_four_have_a_vault() {
        assert!(places().enumerate().all(|(i, p)| p.id as usize == i && place(p.id) == Some(p)));
        assert_eq!((places().count(), places().filter(|p| p.large).count(), place(45)), (45, 4, None));
        for p in places() {
            let points = p.points();
            assert_eq!(points.len(), p.spots().len());
            assert!(points.iter().all(|q| flat([q[0], q[1], q[2]], p.at) < AROUND_M));
            assert_eq!(nearest(p.at, 1.0).map(|n| n.id), Some(p.id));
        }
        assert!(nearest([0.0, 0.0, 0.0], 50.0).is_none());
    }

    #[test]
    fn a_handful_is_light_dear_and_never_more_than_the_room() {
        let mut left = Load([(Loot::Bills, 20), (Loot::Gold, 2), (Loot::Gem, 1)].into());
        assert_eq!(handful(&left, 50 * KG), Load([(Loot::Bills, 4), (Loot::Gem, 1)].into()));
        left.take(Loot::Gem, 1);
        assert_eq!(handful(&left, 50 * KG), Load([(Loot::Gold, 1)].into()), "an ingot by itself");
        assert_eq!(handful(&left, 11 * KG), Load([(Loot::Bills, 5)].into()));
        assert_eq!(handful(&left, 2 * KG), Load([(Loot::Bills, 2)].into()));
        assert!(handful(&left, 900).is_empty() && handful(&Load::default(), 50 * KG).is_empty());
    }

    #[test]
    fn what_is_asked_reads_as_it_was_written() {
        for w in [Work::Spot { place: 20, spot: 3 }, Work::Door { place: 1, id: u64::MAX, at: [1.0, 2.0, 3.0] }, Work::Boot { net: 9 }, Work::Car { net: 0 }] {
            assert_eq!(serde_json::from_str::<Work>(&serde_json::to_string(&w).unwrap()).unwrap(), w);
        }
        assert_eq!(serde_json::from_str::<Did>("{}").unwrap(), Did::default());
    }
}
