//! A raid on a group's base, and the tablet of who has one: what the server and the games say to
//! each other about them, all of it by the phone's lane. The steps themselves are [`crate::perks`]'s,
//! the rules the server's (`online/server/src/core/raid.rs`, `raids.rs`, `tablet.rs`).

use serde::{Deserialize, Serialize};

use crate::loot::{Loot, RAID};
use crate::perks::Perk;

/// [`Play`] or null, by the server itself: the raid the player is in, or on their base.
pub const PLAY: u32 = RAID;
/// [`Crew`], likewise, when it changed.
pub const CREW: u32 = RAID + 1;
/// The numbers of what the game asks about raids start here, and those of the tablet there.
pub const ASKS: u32 = RAID + 0x100;
pub const TABLET: u32 = RAID + 0x10_0000;
/// None of them from here on.
pub const END: u32 = RAID + 0x20_0000;

/// Begins one: [`Start`], answered null once it did.
pub const START: &str = "raid.start";
/// Brings a member back to the base that is attacked; null, answered null.
pub const DEFEND: &str = "raid.defend";
/// [`Tablet`] for null.
pub const HOME: &str = "tab.home";
/// The next step of a [`Perk`], paid by the group: [`Unlock`], answered as [`HOME`].
pub const UNLOCK: &str = "tab.unlock";

/// What starts a refusal that is a sentence for the player.
pub const NO: &str = "est: ";

/// Kept pressed so long, the key begins a raid, or takes a member back.
pub const HOLD_MS: u64 = 1_200;
/// How near to a storage point one loots it, and by how much up or down.
pub const POINT_M: f32 = 2.6;
pub const POINT_HIGH_M: f32 = 2.0;
/// A raider comes back so often.
pub const LIVES: u8 = 3;
pub const LASTS_MS: u64 = 15 * 60_000;
/// Between two raids by the same group, in seconds.
pub const REST_S: i64 = 30 * 60;
/// With nobody at the storage, what was done is undone so many times slower than it was done.
pub const SLOWER: u64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub home: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unlock {
    pub perk: Perk,
    /// The one it goes to: pressed twice, it is paid once.
    pub level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The storage is still whole.
    On,
    /// It was looted: the raiders leave.
    Leaves,
    Over,
}

/// A raid, for one of those in it. Times are what is left, in milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub home: i64,
    pub name: String,
    pub door: [f32; 4],
    /// The player's group attacks.
    pub raids: bool,
    /// The raiders' group and the one that owns the base.
    pub by: String,
    pub of: String,
    pub phase: Phase,
    pub left: u32,
    /// How long the storage was held, of how much; `holds`: it goes up.
    pub done: u32,
    pub need: u32,
    #[serde(default)]
    pub holds: bool,
    /// Where it is opened, as the games have it: in the interior, or in the world.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f32; 3]>,
    /// Of both sides, those standing there now.
    pub raiders: u8,
    pub owners: u8,
    /// A raider's returns left; until the next, when down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lives: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<u32>,
    /// The player may still be taken to the base ([`DEFEND`]).
    #[serde(default)]
    pub defend: bool,
    /// Where the raiders are, for the group that has the [`Perk::Radar`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen: Vec<[f32; 3]>,
    /// What was taken, and how much of it is in the player's own bag, in kinds and numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub took: Vec<(Loot, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mine: Vec<(Loot, u32)>,
    /// Once over: whether the player's side won, and why in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won: Option<bool>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

impl Play {
    /// Whether these say the same but for the time that went by.
    pub fn same(&self, other: &Play) -> bool {
        let timeless = |p: &Play| Play { left: 0, done: 0, back: p.back.map(|_| 0), ..p.clone() };
        timeless(self) == timeless(other)
    }

    /// How long the storage was held, `ms` after this was said.
    pub fn done_at(&self, ms: u64) -> u32 {
        let ms = ms.min(u64::from(u32::MAX)) as u32;
        match self.phase {
            Phase::On if self.holds => self.done.saturating_add(ms).min(self.need),
            Phase::On => self.done.saturating_sub(ms / SLOWER as u32),
            _ => self.done,
        }
    }
}

/// Of the player's group, what the game's own menus need to know.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crew {
    /// How many it may be.
    pub most: u8,
    /// Its base, 0: it has none.
    #[serde(default)]
    pub base: i64,
}

/// What the tablet shows that the phone does not know already.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tablet {
    pub tree: Vec<Node>,
    /// In the storage, and what it takes, in grams; the tier the base asks for.
    pub used: i64,
    pub room: i64,
    pub tier: u8,
    pub guards: u8,
    /// What they hold.
    pub arms: String,
    /// Nobody raids it for so many seconds more; 0: one can.
    pub shield: i64,
    /// The last first.
    pub raids: Vec<Past>,
}

/// One kind of step, as a page draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: Perk,
    pub branch: String,
    pub name: String,
    pub about: String,
    pub level: u8,
    /// Price and tier of each.
    pub steps: Vec<(i64, u8)>,
    /// What one has at each level, from 0.
    pub gives: Vec<String>,
    #[serde(default)]
    pub after: Option<(Perk, u8)>,
}

/// A raid the base went through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Past {
    pub by: String,
    /// In seconds, since 1970.
    pub at: i64,
    /// What they left with: names and numbers; none: they were pushed back.
    pub took: Vec<(String, u32)>,
}

/// The tree as a group has it: `tier` and `rank` as [`Perk::gives`].
pub fn tree(level: impl Fn(Perk) -> u8, tier: u8, rank: u8) -> Vec<Node> {
    let node = |p: Perk| Node {
        id: p,
        branch: p.branch().into(),
        name: p.name().into(),
        about: p.about().into(),
        level: level(p),
        steps: p.steps().iter().map(|s| (s.price, s.tier)).collect(),
        gives: (0..=p.most()).map(|l| p.gives(l, tier, rank)).collect(),
        after: p.after(),
    };
    Perk::ALL.into_iter().map(node).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play() -> Play {
        Play {
            home: 3,
            name: "La Planque".into(),
            door: [1.0, 2.0, 3.0, 0.0],
            raids: true,
            by: "Sud".into(),
            of: "Nord".into(),
            phase: Phase::On,
            left: 800_000,
            done: 30_000,
            need: 90_000,
            holds: true,
            points: vec![[1.0, 2.0, 3.0]],
            raiders: 2,
            owners: 0,
            lives: Some(LIVES),
            back: None,
            defend: false,
            seen: vec![],
            took: vec![],
            mine: vec![],
            won: None,
            why: String::new(),
        }
    }

    #[test]
    fn what_is_told_is_read_again_and_time_alone_is_no_news() {
        let p = play();
        let text = serde_json::to_string(&p).unwrap();
        assert!(!text.contains("seen") && !text.contains("won"), "{text}");
        assert_eq!(serde_json::from_str::<Play>(&text).unwrap(), p);
        assert!(p.same(&Play { left: 1, done: 31_000, ..play() }));
        assert!(!p.same(&Play { holds: false, ..play() }) && !p.same(&Play { back: Some(5), ..play() }));
    }

    #[test]
    fn the_ring_goes_up_to_its_end_and_down_slower() {
        let p = play();
        assert_eq!([0, 1_000, 999_999].map(|ms| p.done_at(ms)), [30_000, 31_000, 90_000]);
        let left = Play { holds: false, ..play() };
        assert_eq!([3_000, 999_999].map(|ms| left.done_at(ms)), [29_000, 0]);
        assert_eq!(Play { phase: Phase::Leaves, ..left }.done_at(9_000), 30_000);
    }

    #[test]
    fn the_tree_has_what_comes_before_and_a_word_for_each_level() {
        let all = tree(|p| u8::from(p == Perk::Guards), 3, 2);
        assert_eq!(all.len(), Perk::ALL.len());
        for n in &all {
            assert_eq!(n.gives.len(), n.steps.len() + 1);
            assert!(n.after.is_none_or(|(p, _)| all.iter().any(|o| o.id == p && o.branch == n.branch || p == Perk::Storage)));
            assert_eq!(n.level, u8::from(n.id == Perk::Guards));
        }
        let said = serde_json::to_string(&all).unwrap();
        // `seventh_proto::phone::MOST_CALL` is for questions; an answer goes in pieces all the same.
        assert!(said.contains(r#""id":"storage""#) && said.contains(r#""after":["guards",1]"#) && said.len() < 8_000, "{}", said.len());
    }
}
