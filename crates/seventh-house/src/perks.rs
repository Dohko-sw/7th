//! What a group makes better in its base, step by step: each step is paid from the group's account
//! once its reputation is there. And the rules of a raid, which the steps of the defence change.

use serde::{Deserialize, Serialize};

use crate::loot::{Load, Loot, KG};
use crate::talk::TIERS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Perk {
    Storage = 1,
    Members = 2,
    Guards = 3,
    Weapons = 4,
    Safe = 5,
    Alarm = 6,
    Fence = 7,
    Haulage = 8,
    Medic = 9,
    Radar = 10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub price: i64,
    /// As [`TIERS`], from 1.
    pub tier: u8,
}

const fn step(price: i64, tier: u8) -> Step {
    Step { price, tier }
}

impl Perk {
    pub const ALL: [Perk; 10] =
        [Perk::Storage, Perk::Members, Perk::Medic, Perk::Guards, Perk::Weapons, Perk::Safe, Perk::Alarm, Perk::Radar, Perk::Fence, Perk::Haulage];

    pub fn of(id: u8) -> Option<Perk> {
        Perk::ALL.into_iter().find(|p| *p as u8 == id)
    }

    /// The branch of the tree it is on.
    pub const fn branch(self) -> &'static str {
        match self {
            Perk::Storage | Perk::Members | Perk::Medic => "Organisation",
            Perk::Guards | Perk::Weapons | Perk::Safe | Perk::Alarm | Perk::Radar => "Défense",
            Perk::Fence | Perk::Haulage => "Affaires",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Perk::Storage => "Stockage",
            Perk::Members => "Effectif",
            Perk::Guards => "Gardes",
            Perk::Weapons => "Armement",
            Perk::Safe => "Coffre renforcé",
            Perk::Alarm => "Alarme",
            Perk::Fence => "Receleur",
            Perk::Haulage => "Transport",
            Perk::Medic => "Infirmerie",
            Perk::Radar => "Radar",
        }
    }

    pub const fn about(self) -> &'static str {
        match self {
            Perk::Storage => "Le stockage de la base accepte plus de butin.",
            Perk::Members => "Le groupe peut compter plus de membres.",
            Perk::Guards => "Plus de gardes surveillent la base.",
            Perk::Weapons => "Les gardes sont mieux armés et visent mieux.",
            Perk::Safe => "Il faut plus de temps pour piller le coffre.",
            Perk::Alarm => "Les membres sont prévenus plus tôt d'un raid.",
            Perk::Fence => "Le receleur paie votre butin plus cher.",
            Perk::Haulage => "Louer un camion et sa remorque coûte moins cher.",
            Perk::Medic => "Les membres se soignent tout seuls dans la base.",
            Perk::Radar => "Pendant un raid, la carte montre aux membres où sont les pilleurs.",
        }
    }

    /// Each step in its order: the first takes it to 1.
    pub const fn steps(self) -> &'static [Step] {
        match self {
            Perk::Storage => const { &[step(50_000, 1), step(150_000, 2), step(400_000, 3), step(900_000, 5)] },
            Perk::Members => const { &[step(40_000, 1), step(120_000, 2), step(300_000, 4), step(700_000, 5)] },
            Perk::Guards => const { &[step(60_000, 2), step(180_000, 3), step(450_000, 5)] },
            Perk::Weapons => const { &[step(90_000, 3), step(260_000, 4), step(600_000, 6)] },
            Perk::Safe => const { &[step(80_000, 2), step(240_000, 4), step(550_000, 6)] },
            Perk::Alarm => const { &[step(45_000, 1), step(140_000, 3)] },
            Perk::Fence => const { &[step(100_000, 2), step(300_000, 4), step(800_000, 6)] },
            Perk::Haulage => const { &[step(70_000, 2), step(200_000, 4)] },
            Perk::Medic => const { &[step(55_000, 1), step(160_000, 3)] },
            Perk::Radar => const { &[step(220_000, 4)] },
        }
    }

    /// What must be had before its first step.
    pub const fn after(self) -> Option<(Perk, u8)> {
        match self {
            Perk::Weapons | Perk::Safe => Some((Perk::Guards, 1)),
            Perk::Haulage => Some((Perk::Storage, 1)),
            Perk::Radar => Some((Perk::Alarm, 1)),
            _ => None,
        }
    }

    pub const fn most(self) -> u8 {
        self.steps().len() as u8
    }

    /// What a group has of it at a level, for a player: `tier`, the one its base asks for, and
    /// `rank`, the one its own reputation reached.
    pub fn gives(self, level: u8, tier: u8, rank: u8) -> String {
        let minutes = |ms: u64| match (ms / 60_000, ms / 1_000 % 60) {
            (m, 0) => format!("{m} min"),
            (m, s) => format!("{m} min {s}"),
        };
        match self {
            Perk::Storage => kilos(storage(tier, level)),
            Perk::Members => format!("{} membres", members(level)),
            Perk::Medic => medic_ms(level).map_or("Pas de soins".into(), |ms| format!("Soignés en {} s", ms / 1_000)),
            Perk::Guards => match guards(level) {
                0 => "Gardes de départ".into(),
                n => format!("{n} gardes de plus"),
            },
            Perk::Weapons => crate::guards::arms(armed(rank, level)),
            Perk::Safe => minutes(sack_ms(level)),
            Perk::Alarm => ["Prévenus au pillage", "Prévenus au début du raid", "Prévenus dès l'intrusion"][usize::from(level).min(2)].into(),
            Perk::Radar => if level == 0 { "Pilleurs cachés" } else { "Pilleurs sur la carte" }.into(),
            Perk::Fence => format!("{} % du prix", sale(level)),
            Perk::Haulage => format!("{} % du tarif", rent(level)),
        }
    }
}

/// What a base's storage takes in grams: `tier`, the one the base asks for, from 1.
pub fn storage(tier: u8, level: u8) -> i64 {
    const FIRST: [i64; TIERS.len()] = [1_000, 1_500, 2_500, 4_000, 6_000, 9_000, 14_000];
    const MORE: [i64; 5] = [100, 130, 170, 220, 300];
    FIRST[usize::from(tier.max(1) - 1).min(TIERS.len() - 1)] * KG * MORE[usize::from(level).min(4)] / 100
}

/// How many a group may be. One that is more already stays so and takes nobody in.
pub fn members(level: u8) -> usize {
    [6, 8, 10, 13, 16][usize::from(level).min(4)]
}

/// Hurt and in the base, a member is whole again after this.
pub fn medic_ms(level: u8) -> Option<u64> {
    [None, Some(30_000), Some(10_000)][usize::from(level).min(2)]
}

/// "2 500 kg", as a player reads it.
pub fn kilos(grams: i64) -> String {
    let n = (grams / KG).to_string();
    let spaced: Vec<&str> = n.as_bytes().rchunks(3).rev().map(|c| std::str::from_utf8(c).unwrap_or("")).collect();
    format!("{} kg", spaced.join(" "))
}

/// So many guards more.
pub fn guards(level: u8) -> usize {
    [0, 2, 4, 6][usize::from(level).min(3)]
}

/// The tier their weapons and their aim are of ([`crate::guards::kit`]).
pub fn armed(tier: u8, level: u8) -> u8 {
    (tier.max(1) + level.min(3)).min(TIERS.len() as u8)
}

/// In hundredths of the price.
pub fn sale(level: u8) -> i64 {
    [100, 105, 110, 115][usize::from(level).min(3)]
}

pub fn rent(level: u8) -> i64 {
    [100, 75, 50][usize::from(level).min(2)]
}

/// Someone has to stay by the storage so long to loot it.
pub fn sack_ms(level: u8) -> u64 {
    [90_000, 120_000, 150_000, 180_000][usize::from(level).min(3)]
}

/// Of the loot in the storage, in hundredths of its worth: never a weapon, nor the account.
pub const SACKED: u32 = 5;
/// After a raid that took something nobody raids this base for so long, in seconds.
pub const SHIELD_S: i64 = 24 * 3_600;

/// What raiders leave with, never worth more than that part: as much of each kind, and for the
/// pieces that do not divide, the dearest that still fit.
pub fn sacked(there: &Load) -> Load {
    let part = |n: i64| n * i64::from(SACKED) / 100;
    let mut took = Load(there.0.iter().map(|(&what, &n)| (what, part(n.into()) as u32)).filter(|k| k.1 > 0).collect());
    let mut left = part(there.price()) - took.price();
    let mut kinds: Vec<Loot> = there.0.keys().copied().collect();
    kinds.sort_by_key(|l| std::cmp::Reverse(l.info().price));
    for what in kinds {
        let price = what.info().price;
        let n = (left / price).min(i64::from(there.n(what) - took.n(what)));
        took.add(what, n as u32);
        left -= n * price;
    }
    took
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_asks_no_less_than_the_one_before() {
        for p in Perk::ALL {
            assert!(Perk::of(p as u8) == Some(p) && !p.steps().is_empty());
            assert!(p.steps().windows(2).all(|s| s[0].price < s[1].price && s[0].tier <= s[1].tier), "{p:?}");
            assert!(p.steps().iter().all(|s| (1..=TIERS.len() as u8).contains(&s.tier)));
            assert!(p.after().is_none_or(|(before, n)| before != p && n <= before.most()));
        }
    }

    #[test]
    fn every_step_changes_something() {
        let kinds: [(Perk, fn(u8) -> i64); 8] = [
            (Perk::Storage, |l| storage(1, l)),
            (Perk::Members, |l| members(l) as i64),
            (Perk::Guards, |l| guards(l) as i64),
            (Perk::Weapons, |l| i64::from(armed(1, l))),
            (Perk::Safe, |l| sack_ms(l) as i64),
            (Perk::Fence, sale),
            (Perk::Haulage, |l| -rent(l)),
            (Perk::Medic, |l| -medic_ms(l).map_or(i64::MAX, |ms| ms as i64)),
        ];
        for (p, f) in kinds {
            assert!((0..p.most()).all(|l| f(l) < f(l + 1)), "{p:?}");
            assert_eq!(f(p.most()), f(200), "{p:?}: nothing past its last step");
        }
        assert!((1..7).all(|t| storage(t, 0) < storage(t + 1, 0)) && storage(0, 0) == storage(1, 0));
        assert_eq!((members(0), members(200)), (6, 16));
        for p in Perk::ALL {
            let all: Vec<String> = (0..=p.most()).map(|l| p.gives(l, 3, 2)).collect();
            assert!(all.windows(2).all(|w| w[0] != w[1]), "{p:?}: a player sees what it changes: {all:?}");
        }
        assert_eq!((Perk::Storage.gives(0, 3, 1), Perk::Storage.gives(1, 3, 1), Perk::Safe.gives(0, 1, 1)), ("2 500 kg".into(), "3 250 kg".into(), "1 min 30".into()));
        assert_eq!(["900 kg", "56 000 kg"], [kilos(900_000), kilos(56_000_000)].each_ref().map(String::as_str));
    }

    #[test]
    fn raiders_never_take_more_than_a_twentieth() {
        let of = |all: &[(Loot, u32)]| sacked(&Load(all.iter().copied().collect()));
        let load = |all: &[(Loot, u32)]| Load(all.iter().copied().collect());
        assert_eq!(of(&[]), Load::default());
        assert_eq!(of(&[(Loot::Gold, 2)]), Load::default(), "a bar would be half of it");
        assert_eq!(of(&[(Loot::Bills, 1_000)]), load(&[(Loot::Bills, 50)]));
        assert_eq!(of(&[(Loot::Bills, 41), (Loot::Gem, 100), (Loot::Gold, 2)]), load(&[(Loot::Bills, 2), (Loot::Gem, 6)]));
        for n in 0..200 {
            let there = load(&[(Loot::Bills, n), (Loot::Jewel, 3 * n), (Loot::Gold, n / 7), (Loot::Pills, 11)]);
            assert!(sacked(&there).price() * 100 <= there.price() * i64::from(SACKED));
        }
    }
}
