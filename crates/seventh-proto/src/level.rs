//! Levels: how much experience each takes, what everything is worth, and the two messages about
//! them. The game says what the player did (DEED, no answer); the server alone counts, and says
//! what it made of it (LEVEL). Nothing here is a secret: the game shows the same table.
//!
//! The last level takes [`TOP_XP`], and nobody gets more than [`PER_HOUR`] for an hour they really
//! played ([`most_after`]): at least a thousand hours, whatever is found to earn faster.

use crate::blob::KIND_LEVEL;

/// The last level; a new character is at 0.
pub const TOP: u16 = 1000;
pub const TOP_XP: u64 = xp_for(TOP);
/// The most an hour of play gives, and what may be had ahead of it.
pub const PER_HOUR: u64 = 9_950;
pub const HEAD_START: u64 = 5_000;

/// All the experience it takes to be at `level`.
pub const fn xp_for(level: u16) -> u64 {
    let n = if level > TOP { TOP } else { level } as u64;
    100 * n + 99 * n * n / 10
}

pub fn level_of(xp: u64) -> u16 {
    let (mut lo, mut hi) = (0, TOP);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if xp_for(mid) <= xp {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// The level, what was gained since it, and what it takes to the next (0 at the top).
pub fn progress(xp: u64) -> (u16, u64, u64) {
    let level = level_of(xp);
    let need = if level == TOP { 0 } else { xp_for(level + 1) - xp_for(level) };
    (level, xp - xp_for(level).min(xp), need)
}

/// The most experience anyone has after so long in the world.
pub fn most_after(played_s: u64) -> u64 {
    (HEAD_START + played_s * PER_HOUR / 3600).min(TOP_XP)
}

/// What experience was gained for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Why {
    /// Nothing gained: where the character is, on the way in.
    Arrival = 0,
    CleanEscape = 1,
    Escape = 2,
    MessyEscape = 3,
    Bank = 4,
    Jeweller = 5,
    Valuables = 6,
    Shop = 7,
    /// Three minutes in the world, alone and with one's group.
    Presence = 8,
    Group = 9,
    Drive = 10,
    OnFoot = 11,
    Survival = 12,
    Purchase = 13,
    Race = 14,
    Activity = 15,
}

impl Why {
    const ALL: [Why; 16] = [
        Why::Arrival, Why::CleanEscape, Why::Escape, Why::MessyEscape, Why::Bank, Why::Jeweller, Why::Valuables, Why::Shop,
        Why::Presence, Why::Group, Why::Drive, Why::OnFoot, Why::Survival, Why::Purchase, Why::Race, Why::Activity,
    ];

    pub fn text(self) -> &'static str {
        match self {
            Why::Arrival => "",
            Why::CleanEscape => "Police semée proprement",
            Why::Escape => "Police semée",
            Why::MessyEscape => "Police semée de justesse",
            Why::Bank => "Banque braquée",
            Why::Jeweller => "Bijouterie braquée",
            Why::Valuables => "Magasin de valeur braqué",
            Why::Shop => "Commerce braqué",
            Why::Presence => "Temps de jeu",
            Why::Group => "Temps en groupe",
            Why::Drive => "Kilomètres parcourus",
            Why::OnFoot => "Exploration à pied",
            Why::Survival => "En vie depuis 30 minutes",
            Why::Purchase => "Achat",
            Why::Race => "Course",
            Why::Activity => "Activité",
        }
    }
}

/// A chase the player got out of, as the game saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chase {
    /// The most there were.
    pub stars: u8,
    pub secs: u16,
    /// Stars gained once it had begun.
    pub rises: u8,
    pub shots: u8,
    /// Of the player's health and of their vehicles', in hundredths.
    pub hurt: u8,
    pub damage: u8,
}

/// Under this many seconds a chase was hardly one.
const SHORT_CHASE_S: u16 = 20;
const STARS: [u32; 7] = [0, 80, 200, 450, 900, 1_500, 2_200];

impl Chase {
    /// 100: not a scratch, not a shot, not one star more.
    pub fn clean(&self) -> u32 {
        let lost = 15 * self.rises.min(6) as u32
            + if self.shots > 0 { 15 + 2 * self.shots.min(15) as u32 } else { 0 }
            + 3 * self.hurt.min(100) as u32 / 10
            + 3 * self.damage.min(100) as u32 / 10;
        100u32.saturating_sub(lost)
    }

    fn why(&self) -> Why {
        match self.clean() {
            80.. => Why::CleanEscape,
            45..80 => Why::Escape,
            _ => Why::MessyEscape,
        }
    }

    /// From half to one and a half times what the stars are worth.
    fn worth(&self) -> u32 {
        let full = STARS[self.stars.min(6) as usize] * (50 + self.clean()) / 100;
        if self.secs < SHORT_CHASE_S { full / 3 } else { full }
    }
}

/// What can be robbed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Bank,
    Jeweller,
    /// Guns, pawnbrokers, loans, electronics.
    Valuables,
    Shop,
}

/// KIND_DEED: something the player did that only their game can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Escaped(Chase),
    /// Out of there with `haul` dollars; `place`: which of the map's.
    Robbed { target: Target, place: u16, haul: u32 },
}

/// A robbery is worth its place, and up to so much more for what was taken.
const HAUL_PER_XP: u32 = 20;

impl Deed {
    pub fn why(&self) -> Why {
        match self {
            Deed::Escaped(c) => c.why(),
            Deed::Robbed { target: Target::Bank, .. } => Why::Bank,
            Deed::Robbed { target: Target::Jeweller, .. } => Why::Jeweller,
            Deed::Robbed { target: Target::Valuables, .. } => Why::Valuables,
            Deed::Robbed { target: Target::Shop, .. } => Why::Shop,
        }
    }

    pub fn worth(&self) -> u32 {
        match self {
            Deed::Escaped(c) => c.worth(),
            Deed::Robbed { target, haul, .. } => {
                let base = match target {
                    Target::Bank => 2_500,
                    Target::Jeweller => 1_500,
                    Target::Valuables => 600,
                    Target::Shop => 300,
                };
                base + (haul / HAUL_PER_XP).min(base / 2)
            }
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        match self {
            Deed::Escaped(c) => {
                let s = c.secs.to_le_bytes();
                vec![1, c.stars, s[0], s[1], c.rises, c.shots, c.hurt, c.damage]
            }
            Deed::Robbed { target, place, haul } => {
                let mut v = vec![2, *target as u8];
                v.extend_from_slice(&place.to_le_bytes());
                v.extend_from_slice(&haul.to_le_bytes());
                v
            }
        }
    }

    pub fn decode(b: &[u8]) -> Option<Deed> {
        match *b {
            [1, stars @ 1..=6, a, b, rises, shots, hurt @ 0..=100, damage @ 0..=100] => {
                Some(Deed::Escaped(Chase { stars, secs: u16::from_le_bytes([a, b]), rises, shots, hurt, damage }))
            }
            [2, target @ 0..=3, p, q, h0, h1, h2, h3] => Some(Deed::Robbed {
                target: [Target::Bank, Target::Jeweller, Target::Valuables, Target::Shop][target as usize],
                place: u16::from_le_bytes([p, q]),
                haul: u32::from_le_bytes([h0, h1, h2, h3]),
            }),
            _ => None,
        }
    }
}

/// Every three minutes in the world, alone or with one's group.
pub const PRESENCE_MS: u64 = 180_000;
pub const PRESENCE: u32 = 30;
pub const WITH_GROUP: u32 = 100;
/// So many metres driven, on foot, and this long alive.
pub const DRIVE_M: f32 = 5_000.0;
pub const DRIVE: u32 = 60;
pub const FOOT_M: f32 = 1_000.0;
pub const FOOT: u32 = 40;
pub const SURVIVAL_MS: u64 = 1_800_000;
pub const SURVIVAL: u32 = 200;
/// The same thing done again within this long is worth less each time ([`again`]).
pub const TIRED_MS: u64 = 1_800_000;
/// The same place is not robbed again before.
pub const PLACE_AGAIN_MS: u64 = 2_700_000;

/// What `spent` dollars in one go are worth.
pub fn purchase(spent: i64) -> u32 {
    if spent < 20 { 0 } else { (spent / 20).clamp(5, 150) as u32 }
}

/// `xp` with so many of one's group near: a tenth more for each, up to three.
pub fn with_group(xp: u32, mates: usize) -> u32 {
    xp * (10 + mates.min(3) as u32) / 10
}

/// `xp` for something done `times` already within [`TIRED_MS`].
pub fn again(xp: u32, times: usize) -> u32 {
    match times {
        0..3 => xp,
        3..6 => xp * 6 / 10,
        _ => xp * 3 / 10,
    }
}

/// A race or an activity finished `rank`th (from 1) of `of`: more for the first, and more against
/// more people. For the server's own races, to come.
pub fn ranked(race: bool, rank: u8, of: u8) -> u32 {
    if rank == 0 || rank > of {
        return 0;
    }
    let base = if race { 800 } else { 500 };
    let share = match rank {
        1 => 100,
        2 => 75,
        3 => 60,
        4 => 45,
        _ => 30,
    };
    base * share / 100 * (50 + 10 * of.min(10) as u32) / 100
}

/// KIND_LEVEL: what the character has now, and what was just gained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gain {
    pub xp: u64,
    pub gain: u32,
    pub why: Why,
}

impl Gain {
    pub const KIND: u8 = KIND_LEVEL;

    pub fn encode(&self) -> Vec<u8> {
        let mut v = self.xp.to_le_bytes().to_vec();
        v.extend_from_slice(&self.gain.to_le_bytes());
        v.push(self.why as u8);
        v
    }

    pub fn decode(b: &[u8]) -> Option<Gain> {
        if b.len() != 13 {
            return None;
        }
        Some(Gain {
            xp: u64::from_le_bytes(b[..8].try_into().ok()?),
            gain: u32::from_le_bytes(b[8..12].try_into().ok()?),
            why: *Why::ALL.get(b[12] as usize)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thousand_levels_take_a_thousand_hours_at_least() {
        assert_eq!((level_of(0), level_of(108), level_of(109), xp_for(2)), (0, 0, 1, 239));
        for level in 1..=TOP {
            assert!(xp_for(level) > xp_for(level - 1));
            assert_eq!((level_of(xp_for(level)), level_of(xp_for(level) - 1)), (level, level - 1));
        }
        assert_eq!((TOP_XP, level_of(u64::MAX)), (10_000_000, TOP));
        assert_eq!(progress(xp_for(10) + 5), (10, 5, xp_for(11) - xp_for(10)));
        assert_eq!(progress(TOP_XP), (TOP, 0, 0));
        assert!(most_after(1_000 * 3600) < TOP_XP, "not one minute less");
        assert_eq!(most_after(1_010 * 3600), TOP_XP);
    }

    #[test]
    fn a_clean_escape_is_worth_more_than_a_messy_one() {
        let clean = Chase { stars: 3, secs: 120, ..Chase::default() };
        let messy = Chase { rises: 2, shots: 30, hurt: 60, damage: 80, ..clean };
        assert_eq!((clean.clean(), clean.worth(), clean.why()), (100, 675, Why::CleanEscape));
        assert_eq!((messy.clean(), messy.worth(), messy.why()), (0, 225, Why::MessyEscape));
        let one_shot = Deed::Escaped(Chase { shots: 1, damage: 30, ..clean });
        assert_eq!((one_shot.why(), one_shot.worth()), (Why::Escape, 558));
        assert_eq!(Chase { secs: 5, ..clean }.worth(), 225);
        let worst = Chase { stars: 255, rises: 255, shots: 255, hurt: 255, damage: 255, secs: u16::MAX };
        assert_eq!(worst.worth(), 1_100, "no overflow");
    }

    #[test]
    fn the_rest_of_the_table() {
        let rob = |target, haul| Deed::Robbed { target, place: 1, haul }.worth();
        assert_eq!((rob(Target::Shop, 0), rob(Target::Shop, 1_000), rob(Target::Shop, u32::MAX)), (300, 350, 450));
        assert!(rob(Target::Bank, 0) > rob(Target::Jeweller, 9_999_999));
        assert_eq!([0, 1, 2, 3, 9].map(|m| with_group(100, m)), [100, 110, 120, 130, 130]);
        assert_eq!([0, 2, 3, 6].map(|n| again(100, n)), [100, 100, 60, 30]);
        assert_eq!([5, 20, 1_000, 1_000_000].map(purchase), [0, 5, 50, 150]);
        assert!(ranked(true, 1, 8) > ranked(true, 2, 8) && ranked(true, 1, 8) > ranked(true, 1, 2));
        assert!(ranked(true, 1, 8) > ranked(false, 1, 8));
        assert_eq!((ranked(true, 0, 8), ranked(true, 9, 8)), (0, 0));
    }

    #[test]
    fn deeds_and_gains_come_back_and_nonsense_does_not() {
        for d in [
            Deed::Escaped(Chase { stars: 6, secs: 700, rises: 1, shots: 9, hurt: 100, damage: 3 }),
            Deed::Robbed { target: Target::Valuables, place: 300, haul: 70_000 },
        ] {
            let b = d.encode();
            assert_eq!(Deed::decode(&b), Some(d));
            assert!((0..b.len()).all(|cut| Deed::decode(&b[..cut]).is_none()));
        }
        assert_eq!(Deed::decode(&[1, 7, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(Deed::decode(&[2, 4, 0, 0, 0, 0, 0, 0]), None);
        for why in Why::ALL {
            let g = Gain { xp: 9_999_999, gain: 7, why };
            assert_eq!(Gain::decode(&g.encode()), Some(g));
        }
        assert_eq!(Gain::decode(&[0; 12]), None);
        let mut b = Gain { xp: 1, gain: 1, why: Why::Shop }.encode();
        b[12] = 16;
        assert_eq!(Gain::decode(&b), None);
    }
}
