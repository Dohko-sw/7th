//! What is stolen, and what it takes to steal it: the loot with its weight and its price, the bags
//! that carry it, the tools that open things, what fits in a vehicle and behind a truck. The
//! server alone keeps and counts all of it: none of this is in the game's own inventory, which a
//! game says itself. See `docs/online-loot.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const KG: i64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Loot {
    /// A bundle of marked bills.
    Bills = 1,
    Jewel = 2,
    Watch = 3,
    Gem = 4,
    Gold = 5,
    Weed = 6,
    Coke = 7,
    Pills = 8,
    // What Jason and Lucia sell besides ([`crate::deal`]). Games from before do not know these:
    // [`Loot::is_late`].
    Acid = 9,
    AcidBag = 10,
    Drank = 11,
    Crystal = 12,
    Shrooms = 13,
    VapeOil = 14,
    Steroids = 15,
    HalfCoke = 16,
    CutCoke = 17,
    Ecstasy = 18,
    Molly = 19,
    CokeBag = 20,
    Joint = 21,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    pub name: &'static str,
    /// Of one.
    pub grams: i64,
    /// What the fence pays for one.
    pub price: i64,
    /// Its item in the game, for its picture and its name there.
    pub item: u32,
    /// What lies there in the world.
    pub model: &'static str,
}

impl Loot {
    pub const ALL: [Loot; 21] = [
        Loot::Bills,
        Loot::Jewel,
        Loot::Watch,
        Loot::Gem,
        Loot::Gold,
        Loot::Weed,
        Loot::Coke,
        Loot::Pills,
        Loot::Acid,
        Loot::AcidBag,
        Loot::Drank,
        Loot::Crystal,
        Loot::Shrooms,
        Loot::VapeOil,
        Loot::Steroids,
        Loot::HalfCoke,
        Loot::CutCoke,
        Loot::Ecstasy,
        Loot::Molly,
        Loot::CokeBag,
        Loot::Joint,
    ];

    pub fn of(id: u8) -> Option<Loot> {
        Loot::ALL.into_iter().find(|l| *l as u8 == id)
    }

    /// Not known by the games from before it: one in a message and they read none of it.
    pub const fn is_late(self) -> bool {
        self as u8 > Loot::Pills as u8
    }

    pub const fn info(self) -> Info {
        let (name, grams, price, item, model) = match self {
            Loot::Bills => ("Billets marqués", 1_000, 900, 0x0E75_D177, "prop_am_com_cash_pile_used_01a"),
            Loot::Jewel => ("Bijoux", 300, 450, 0, "prop_am_jewel_necklace_02a"),
            Loot::Watch => ("Montre de luxe", 200, 600, 0, "prop_am_jewel_watch_01b"),
            Loot::Gem => ("Pierres précieuses", 100, 1_200, 0, "prop_am_jewel_earring_01b"),
            Loot::Gold => ("Lingot d'or", 12_000, 15_000, 0xB6FB_86ED, "prop_am_com_cash_pile_used_04a"),
            Loot::Weed => ("Herbe", 1_000, 500, 0xBEFB_879F, "prop_am_com_drugs_weed_bagged_01a"),
            Loot::Coke => ("Cocaïne", 1_000, 1_800, 0xE60D_02F5, "prop_am_com_drugs_coke_bagged_mymy_01a"),
            Loot::Pills => ("Pilules", 200, 350, 0x8F9D_8CFA, "prop_am_com_drugs_pharma_bagged_01a"),
            Loot::Acid => ("Acide", 100, 500, 0x1447_376B, "prop_am_medicine_bottle_01a"),
            Loot::AcidBag => ("Sachet d'acide", 50, 200, 0xAFE9_DBAA, "prop_am_bags_resealable_01a"),
            Loot::Drank => ("Purple Drank", 500, 150, 0x2344_AD8C, "prop_am_cup_polystyrene_01a"),
            Loot::Crystal => ("Cristal", 500, 900, 0x446B_2FFD, "prop_am_crack_ingredient_01a"),
            Loot::Shrooms => ("Champignons", 200, 160, 0x849E_FA14, "prop_am_com_drugs_mushrooms_bagged_01a"),
            Loot::VapeOil => ("Huile à vapoter", 100, 180, 0xB090_43FB, "prop_am_vape_01b"),
            Loot::Steroids => ("Anabolisants", 200, 260, 0xB86E_6A13, "prop_am_rub_drugs_syringe_01a"),
            Loot::HalfCoke => ("Demi-pain de cocaïne", 500, 950, 0xC406_8DE5, "prop_am_com_drugs_coke_bagged_01a"),
            Loot::CutCoke => ("Pain de cocaïne entamé", 800, 1_400, 0xD298_FD10, "prop_am_com_drugs_coke_bagged_01b"),
            Loot::Ecstasy => ("Ecstasy", 200, 420, 0xED5F_EE9F, "prop_am_pill_packet_01a"),
            Loot::Molly => ("Molly", 200, 480, 0xF7E3_4C21, "prop_am_com_pills_bottle_02a"),
            Loot::CokeBag => ("Sachet de coke", 50, 100, 0x86C4_F67D, "prop_am_coke_bag_01a"),
            Loot::Joint => ("Joint", 10, 20, 0xA1DE_5A95, "prop_am_joint_01a"),
        };
        Info { name, grams, price, item, model }
    }
}

/// So many of each. Never one with none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load(pub BTreeMap<Loot, u32>);

impl Load {
    pub fn grams(&self) -> i64 {
        self.0.iter().map(|(l, n)| l.info().grams * i64::from(*n)).sum()
    }

    pub fn price(&self) -> i64 {
        self.0.iter().map(|(l, n)| l.info().price * i64::from(*n)).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn n(&self, what: Loot) -> u32 {
        self.0.get(&what).copied().unwrap_or(0)
    }

    pub fn add(&mut self, what: Loot, n: u32) {
        if n > 0 {
            *self.0.entry(what).or_default() += n;
        }
    }

    /// Up to `n`: how many there were.
    pub fn take(&mut self, what: Loot, n: u32) -> u32 {
        let had = self.n(what);
        let n = n.min(had);
        if n == had {
            self.0.remove(&what);
        } else {
            self.0.insert(what, had - n);
        }
        n
    }

    /// What a game from before the late kinds reads of it ([`Loot::is_late`]).
    pub fn early(&self) -> Load {
        Load(self.0.iter().filter(|(l, _)| !l.is_late()).map(|(l, n)| (*l, *n)).collect())
    }

    /// The best of it that fits in `room` grams, dearest for its weight first.
    pub fn best(&self, room: i64) -> Load {
        let mut kinds: Vec<(Loot, u32)> = self.0.iter().map(|(l, n)| (*l, *n)).collect();
        kinds.sort_by_key(|(l, _)| std::cmp::Reverse(l.info().price * KG / l.info().grams));
        let (mut left, mut best) = (room, Load::default());
        for (what, n) in kinds {
            let n = n.min(fits(what, left));
            left -= what.info().grams * i64::from(n);
            best.add(what, n);
        }
        best
    }
}

/// How many of it `room` grams take.
pub fn fits(what: Loot, room: i64) -> u32 {
    (room.max(0) / what.info().grams).min(i64::from(u32::MAX)) as u32
}

/// What one carries loot in: without one, none is taken. A character has one, the last bought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Bag {
    Small = 1,
    Sport = 2,
    Large = 3,
}

/// What something asks before it is sold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sold {
    pub name: &'static str,
    pub price: i64,
    /// The character's level.
    pub level: u16,
    /// The group's tier, from 1, as [`crate::talk::TIERS`]: it is the group that pays. 0: anyone.
    pub tier: u8,
}

impl Bag {
    pub const ALL: [Bag; 3] = [Bag::Small, Bag::Sport, Bag::Large];

    pub fn of(id: u8) -> Option<Bag> {
        Bag::ALL.into_iter().find(|b| *b as u8 == id)
    }

    /// In grams.
    pub const fn room(self) -> i64 {
        match self {
            Bag::Small => 15 * KG,
            Bag::Sport => 30 * KG,
            Bag::Large => 50 * KG,
        }
    }

    pub const fn sold(self) -> Sold {
        let (name, price, level) = match self {
            Bag::Small => ("Petit sac", 2_500, 0),
            Bag::Sport => ("Sac de sport", 9_000, 15),
            Bag::Large => ("Grand sac", 25_000, 40),
        };
        Sold { name, price, level, tier: 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Tool {
    /// Forces the boots of vehicles.
    Crowbar = 1,
    /// Opened locked doors; of no use now.
    SnapGun = 2,
    /// Takes a vehicle without its alarm.
    KeyCloner = 3,
    /// Opened vaults; of no use now.
    Drill = 4,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Crowbar, Tool::SnapGun, Tool::KeyCloner, Tool::Drill];

    /// Those that serve: what is taken in a shop or a bank is opened as the game itself has it, so
    /// the others are sold no more. Who has one keeps it.
    pub const SERVES: [Tool; 2] = [Tool::Crowbar, Tool::KeyCloner];

    pub fn of(id: u8) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| *t as u8 == id)
    }

    pub const fn sold(self) -> Sold {
        let (name, price, level, tier) = match self {
            Tool::Crowbar => ("Pied-de-biche", 1_500, 5, 0),
            Tool::SnapGun => ("Pistolet à crocheter", 6_000, 25, 0),
            Tool::KeyCloner => ("Cloneur de clé", 9_000, 35, 0),
            Tool::Drill => ("Perceuse à coffre", 45_000, 0, 3),
        };
        Sold { name, price, level, tier }
    }

    /// How often a new one serves.
    pub const fn uses(self) -> u32 {
        match self {
            Tool::Crowbar => 25,
            Tool::SnapGun => 12,
            Tool::KeyCloner => 10,
            Tool::Drill => 3,
        }
    }

    /// How long the work is, before the skill of whoever does it.
    pub const fn work_ms(self) -> u64 {
        match self {
            Tool::Crowbar => 6_000,
            Tool::SnapGun => 4_000,
            Tool::KeyCloner => 5_000,
            Tool::Drill => 75_000,
        }
    }
}

/// What a character has on them to steal with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kit {
    pub bag: Option<Bag>,
    /// What is in it.
    pub load: Load,
    /// How often each still serves.
    pub tools: Vec<(Tool, u32)>,
}

impl Kit {
    pub fn uses(&self, tool: Tool) -> u32 {
        self.tools.iter().find(|t| t.0 == tool).map_or(0, |t| t.1)
    }

    /// In grams.
    pub fn room_left(&self) -> i64 {
        (self.bag.map_or(0, Bag::room) - self.load.grams()).max(0)
    }
}

/// The numbers of what the server says by itself to a game, as [`crate::race::RACE`]: the player's
/// [`Kit`], at their arrival and at each change; and those kept for a robbery, a delivery and a raid,
/// each with what the game asks about it from there on.
pub const KIT: u32 = 0x5B00_0000;
pub const ROB: u32 = 0x5C00_0000;
pub const HAUL: u32 = 0x5D00_0000;
pub const RAID: u32 = 0x5E00_0000;

/// What the boot of a vehicle takes, in grams; 0: it has none.
pub fn trunk(model: u64) -> i64 {
    KG * match crate::vehicles::class_of(model) {
        Some("Supercars") => 40,
        Some("Sportives" | "Classiques") => 80,
        Some("Coupés et berlines" | "Muscle cars") => 150,
        Some("Tout-terrain") => 250,
        Some("SUV et pick-up") => 300,
        Some("Police et services") => 200,
        Some("Secours et armée") => 600,
        Some("Vans") => 900,
        Some("Utilitaires") => 1_500,
        Some(_) => 0,
        None => 100,
    }
}

/// What one trailer takes, and what renting one with its truck costs.
pub const TRAILER: i64 = 5_000 * KG;
pub const TRAILER_RENT: i64 = 12_000;

/// How many trailers that much takes.
pub fn trailers(grams: i64) -> u32 {
    (grams.max(0) as u64).div_ceil(TRAILER as u64) as u32
}

/// What the storage of a home that is no base takes.
pub const HOME_ROOM: i64 = 500 * KG;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_counts_itself_and_gives_what_it_has() {
        let mut l = Load::default();
        l.add(Loot::Bills, 10);
        l.add(Loot::Gold, 2);
        l.add(Loot::Coke, 0);
        assert_eq!((l.grams(), l.price(), l.0.len()), (34 * KG, 39_000, 2));
        assert_eq!((l.take(Loot::Bills, 4), l.take(Loot::Gold, 9), l.take(Loot::Gem, 1)), (4, 2, 0));
        assert_eq!(l, Load([(Loot::Bills, 6)].into()));
    }

    #[test]
    fn the_best_of_a_load_goes_first_and_never_over_the_room() {
        let all = Load([(Loot::Bills, 100), (Loot::Gem, 20), (Loot::Gold, 5), (Loot::Weed, 50)].into());
        let bag = all.best(Bag::Small.room());
        assert_eq!(bag, Load([(Loot::Gem, 20), (Loot::Gold, 1), (Loot::Bills, 1)].into()));
        assert!(bag.grams() <= Bag::Small.room());
        assert!(all.best(0).is_empty() && all.best(-5).is_empty());
        assert_eq!(all.best(i64::MAX), all);
    }

    #[test]
    fn every_kind_has_its_number_and_its_name_on_the_wire() {
        assert!(Loot::ALL.iter().all(|l| Loot::of(*l as u8) == Some(*l) && l.info().grams > 0 && l.info().price > 0));
        assert!(Tool::ALL.iter().all(|t| Tool::of(*t as u8) == Some(*t) && t.uses() > 0));
        assert!(Bag::ALL.iter().all(|b| Bag::of(*b as u8) == Some(*b)) && Bag::ALL.is_sorted_by_key(|b| b.room()));
        assert_eq!((Loot::of(0), Tool::of(9), Bag::of(4)), (None, None, None));
        let load = Load([(Loot::Bills, 3)].into());
        assert_eq!(serde_json::to_string(&load).unwrap(), r#"{"bills":3}"#);
        assert_eq!(serde_json::from_str::<Load>(r#"{"bills":3}"#).unwrap(), load);
        assert_eq!(serde_json::to_string(&Tool::SnapGun).unwrap(), r#""snap_gun""#);
    }

    #[test]
    fn a_van_takes_more_than_a_supercar_and_a_heap_takes_two_trailers() {
        let of = |class: &str| crate::vehicles::all().into_iter().find(|v| v.2 == class).map(|v| trunk(v.0) / KG);
        assert_eq!((of("Supercars"), of("Vans"), of("Motos et vélos"), trunk(1) / KG), (Some(40), Some(900), Some(0), 100));
        assert_eq!([0, 1, TRAILER, TRAILER + 1, 3 * TRAILER].map(trailers), [0, 1, 1, 2, 3]);
    }

    #[test]
    fn only_the_groups_buy_what_opens_vaults() {
        assert!(Tool::ALL.iter().all(|t| (t.sold().tier > 0) == (*t == Tool::Drill)));
        assert!(Bag::ALL.iter().all(|b| b.sold().tier == 0) && Bag::Small.sold().level == 0);
    }
}
