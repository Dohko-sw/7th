//! Loot laid in a storage or in the boot of a vehicle, and taken from it: what a game asks, and what
//! it is told. By the lane of the homes ([`crate::talk`]), but [`OFF`] and [`GIVE`], which the phone's
//! carries. What is in the player's own bag comes with their [`crate::loot::Kit`].

use serde::{Deserialize, Serialize};

use crate::loot::{Bag, Load, Loot, Tool};

/// What is in a place ([`At`]): a [`Pile`]. From there on the game is told when it changes, by
/// [`crate::talk::Push::Loot`], as long as the player stays there.
pub const GET: &str = "loot.get";
/// [`Move`]: the [`Pile`] after it.
pub const MOVE: &str = "loot.move";
/// [`Pour`]: the same.
pub const POUR: &str = "loot.pour";
/// [`Lay`]: the bag off one's back, with what is in it. In a place the [`Pile`] after it, on the
/// ground nothing.
pub const LAY: &str = "loot.lay";
/// [`Wear`]: one of those on one's back again, with what is in it; the same answers.
pub const WEAR: &str = "loot.wear";
/// [`Empty`]: what is in one of those of a place, loose in that place. The [`Pile`] after it.
pub const EMPTY: &str = "loot.empty";
/// [`Off`]: the clothes the player took off, all of them.
pub const OFF: &str = "loot.off";
/// For administrators, for themselves: [`Give`].
pub const GIVE: &str = "admin.loot";

/// One reaches the boot of a vehicle from this near to its middle: a long truck, and how late its
/// place is known.
pub const BOOT_M: f32 = 9.0;
/// One takes a bag from the ground from this near.
pub const GROUND_M: f32 = 2.5;
/// Bags in one place, at most.
pub const MOST_SACKS: usize = 20;
/// The boot among its doors.
pub const BOOT: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Where {
    /// The storage of a home, or of a group in its base.
    Home(i64),
    /// The boot of a vehicle, by its net id.
    Car(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct At {
    pub at: Where,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pile {
    pub at: Where,
    pub load: Load,
    /// The bags put in there, what is in them counted in what the place takes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sacks: Vec<Sack>,
    /// What it takes in all, in grams.
    pub room: i64,
    /// One may take from it, not only lay in; not said to those who follow it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take: Option<bool>,
}

impl Pile {
    /// Loose or in a bag, in grams.
    pub fn grams(&self) -> i64 {
        self.load.grams() + self.sacks.iter().map(|s| s.load.grams()).sum::<i64>()
    }
}

/// A bag nobody has on their back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sack {
    pub id: i64,
    pub bag: Bag,
    pub load: Load,
}

/// Without `at`: on the ground, before the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Where>,
}

/// Without `at`: from the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wear {
    pub sack: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Where>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Empty {
    pub sack: i64,
    pub at: Where,
}

/// A bag on the ground, for who sees it ([`crate::talk::Push::Lying`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lying {
    pub id: i64,
    pub bag: Bag,
    /// And its heading.
    pub at: [f32; 4],
    /// Whose, by name.
    pub who: String,
    /// The player's own.
    #[serde(default)]
    pub own: bool,
    /// The player may take it: theirs, or of someone of their group.
    #[serde(default)]
    pub may: bool,
}

/// Up to `n` of one kind, as far as it fits. `take`: out of the place, into the bag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub at: Where,
    pub what: Loot,
    pub n: u32,
    pub take: bool,
}

/// All that fits, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pour {
    pub at: Where,
    pub take: bool,
}

/// Slot, item and colour of each piece that is to go back on as it was. Without `off`: what the
/// server remembers. The answer is the list either way.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Off {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<Vec<(u8, u32, u32)>>,
}

/// To try things: a bag, so many of a kind of loot in it, a tool.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Give {
    #[serde(default)]
    pub bag: Option<Bag>,
    #[serde(default)]
    pub loot: Option<(Loot, u32)>,
    #[serde(default)]
    pub tool: Option<Tool>,
}

/// How often a vehicle with a boot of `room` has to come for so much.
pub fn trips(grams: i64, room: i64) -> u32 {
    if room <= 0 { 0 } else { (grams.max(0) as u64).div_ceil(room as u64).min(u64::from(u32::MAX)) as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::KG;

    #[test]
    fn what_is_asked_is_read_back() {
        let m = Move { at: Where::Car(7), what: Loot::Gold, n: 2, take: true };
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(text, r#"{"at":{"car":7},"what":"gold","n":2,"take":true}"#);
        assert_eq!(serde_json::from_str::<Move>(&text).unwrap(), m);
        assert_eq!(serde_json::from_str::<Off>("{}").unwrap(), Off { off: None });
        assert_eq!(serde_json::from_str::<Give>(r#"{"loot":["bills",5]}"#).unwrap().loot, Some((Loot::Bills, 5)));
        let p = Pile { at: Where::Home(3), load: Load([(Loot::Bills, 4)].into()), sacks: vec![], room: 500 * KG, take: None };
        assert_eq!(serde_json::to_string(&p).unwrap(), r#"{"at":{"home":3},"load":{"bills":4},"room":500000}"#);
        let old: Pile = serde_json::from_str(r#"{"at":{"home":3},"load":{"bills":4},"room":500000}"#).unwrap();
        assert_eq!(old, p, "a server from before the bags");
        let p = Pile { sacks: vec![Sack { id: 9, bag: Bag::Sport, load: Load([(Loot::Gem, 10)].into()) }], ..p };
        assert_eq!((p.grams(), serde_json::from_str::<Pile>(&serde_json::to_string(&p).unwrap()).unwrap()), (5 * KG, p));
        assert_eq!(serde_json::from_str::<Lay>("{}").unwrap(), Lay { at: None });
        assert_eq!(serde_json::to_string(&Wear { sack: 4, at: None }).unwrap(), r#"{"sack":4}"#);
    }

    #[test]
    fn so_much_takes_so_many_trips() {
        assert_eq!([0, 1, 250, 251, 640].map(|kg| trips(kg * KG, 250 * KG)), [0, 1, 1, 2, 3]);
        assert_eq!(trips(KG, 0), 0);
    }
}
