//! The heist, an activity between two teams of players: the attackers steal the money kept at the
//! defenders' place and carry it out; what is still there at the end is the defenders'. Its maps,
//! drawn by administrators ([`Arena`]), its rules, and what the server and the games say about it.
//!
//! All of it goes by the phone's lane (`seventh_proto::phone`), as JSON: what the phone's page asks
//! has routes that start with `act.` (see [`Lobby`]); the game of who plays is told the whole of [`Play`] under
//! the number [`PLAY`] each time something of it changes, and asks [`GRAB`] itself. The maps are
//! made with the homes' tools and go by their lane.

use serde::{Deserialize, Serialize};

use crate::talk::{Site, CORNERS, MOST_NAME};

/// All the maps, for an administrator: answers with `Vec<Arena>`.
pub const ARENAS: &str = "arenas";
/// An [`Arena`], new with an id of 0: answers with all of them.
pub const ARENA_PUT: &str = "arena.put";
/// [`crate::talk::Id`]: answers with those that are left.
pub const ARENA_DROP: &str = "arena.drop";

/// The number of what the server says by itself to the game of a player, as
/// `seventh_proto::phone::ADMIN`: a [`Play`], or `null` once it is over.
pub const PLAY: u32 = 0x5800_0000;
/// Takes a bag of the money one stands by.
pub const GRAB: &str = "act.grab";

pub const MOST_ARENAS: usize = 60;
/// Players of one team.
pub const SIZES: std::ops::RangeInclusive<u8> = 1..=6;
/// The size of both, for who names none.
pub const USUAL: u8 = 3;
pub const LOOTS: std::ops::RangeInclusive<usize> = 1..=8;
pub const OUTS: std::ops::RangeInclusive<usize> = 1..=6;
/// The money of a map, all its places together, and how long a game of it lasts, in seconds.
pub const MONEY: std::ops::RangeInclusive<i64> = 1_000..=2_000_000;
pub const LASTS: std::ops::RangeInclusive<u32> = 60..=900;
pub const USUAL_MONEY: i64 = 30_000;
pub const USUAL_LASTS: u32 = 60;
/// Everything of a map is within this of its first corner.
const REACH_M: f32 = 600.0;
/// The way out may be on the line, or a step past it.
const PAST_M: f32 = 12.0;

/// Bags at each place, and how many one carries.
pub const BAGS: i64 = 4;
pub const CARRIES: usize = 3;
/// The way out is shown once this part of the money was picked up, in hundredths.
pub const SHOWS_OUT: i64 = 15;
/// How near one takes money, picks up a bag that was dropped, and is out.
pub const GRAB_M: f32 = 2.5;
pub const PICK_M: f32 = 1.6;
pub const OUT_M: f32 = 3.0;
pub const BACK_MS: u64 = 15_000;
/// Past the line for this long, one is brought back to where one's team starts.
pub const AWAY_MS: u64 = 8_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Team {
    Attack,
    Defence,
}

/// A map.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Arena {
    pub id: i64,
    pub name: String,
    pub zone: Vec<[f32; 3]>,
    /// Where each team starts and comes back: place and heading.
    pub attack: [f32; 4],
    pub defence: [f32; 4],
    /// Where the money is.
    pub loot: Vec<[f32; 3]>,
    /// One of them, by chance, is the way out.
    pub outs: Vec<[f32; 3]>,
    pub money: i64,
    pub lasts: u32,
}

impl Arena {
    fn site(&self) -> Site {
        Site { zone: self.zone.clone(), ..Site::default() }
    }

    pub fn holds(&self, at: [f32; 3]) -> bool {
        self.site().holds(at)
    }

    /// Why it cannot be played, for who draws it.
    pub fn check(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MOST_NAME {
            return Err(format!("le nom a de 1 à {MOST_NAME} caractères"));
        }
        self.check_places()?;
        if !MONEY.contains(&self.money) {
            return Err("l'argent va de 1 000 à 2 000 000 $".into());
        }
        if !LASTS.contains(&self.lasts) {
            return Err("la durée va de 1 à 15 minutes".into());
        }
        Ok(())
    }

    pub fn check_places(&self) -> Result<(), String> {
        if !CORNERS.contains(&self.zone.len()) {
            return Err(format!("la zone a de {} à {} points", CORNERS.start(), CORNERS.end()));
        }
        let starts = [self.attack, self.defence];
        let all = self.zone.iter().chain(&self.loot).chain(&self.outs).copied().chain(starts.map(|s| [s[0], s[1], s[2]]));
        let from = self.zone[0];
        if all.into_iter().any(|p| !((0..3).all(|k| (p[k] - from[k]).abs() <= REACH_M))) || starts.iter().any(|s| !s[3].is_finite()) {
            return Err(format!("tout doit tenir dans {REACH_M} m"));
        }
        let site = self.site();
        for (at, what) in starts.iter().zip(["le départ des attaquants", "le départ des défenseurs"]) {
            if !site.holds([at[0], at[1], at[2]]) {
                return Err(format!("{what} doit être dans la zone"));
            }
        }
        if !LOOTS.contains(&self.loot.len()) {
            return Err(format!("il faut de {} à {} points d'argent", LOOTS.start(), LOOTS.end()));
        }
        if !self.loot.iter().all(|p| site.holds(*p)) {
            return Err("l'argent doit être dans la zone".into());
        }
        if !OUTS.contains(&self.outs.len()) {
            return Err(format!("il faut de {} à {} sorties", OUTS.start(), OUTS.end()));
        }
        if !self.outs.iter().all(|p| site.holds(*p) || self.off(*p) <= PAST_M) {
            return Err("les sorties doivent être dans la zone ou au bord".into());
        }
        Ok(())
    }

    /// Whether one may be there: on the grounds, or at a way out past their line.
    pub fn reaches(&self, at: [f32; 3]) -> bool {
        self.holds(at) || self.off(at) <= PAST_M + OUT_M
    }

    /// How far a place is from the line of the zone.
    fn off(&self, at: [f32; 3]) -> f32 {
        let n = self.zone.len();
        let to = |i: usize| {
            let (a, b) = (self.zone[i], self.zone[(i + 1) % n]);
            let (d, q) = ([b[0] - a[0], b[1] - a[1]], [at[0] - a[0], at[1] - a[1]]);
            let along = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(0.01)).clamp(0.0, 1.0);
            (q[0] - d[0] * along).hypot(q[1] - d[1] * along)
        };
        (0..n).map(to).fold(f32::MAX, f32::min)
    }

    /// Where the `n`th of a team starts: side by side, in rows, turned the same way.
    pub fn start(&self, team: Team, n: usize) -> [f32; 4] {
        let [x, y, z, turn] = if team == Team::Attack { self.attack } else { self.defence };
        let (across, back) = ((n % 3) as f32 - 1.0, (n / 3) as f32);
        let (s, c) = turn.sin_cos();
        // Ahead is along y at 0 and turns to the left.
        let (right, behind) = ([c, s], [s, -c]);
        let at = |k: usize| right[k] * across * 1.3 + behind[k] * back * 1.4;
        [x + at(0), y + at(1), z, turn]
    }

    /// What each place holds; the first has what cannot be shared.
    pub fn piles(&self) -> Vec<i64> {
        let n = self.loot.len().max(1) as i64;
        let each = self.money / n;
        (0..n).map(|i| if i == 0 { self.money - each * (n - 1) } else { each }).collect()
    }

    /// The bag one takes from a place that had `whole` and has `left`.
    pub fn bag(whole: i64, left: i64) -> i64 {
        let one = (whole / BAGS).max(1);
        if left < 2 * one { left } else { one }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Everyone is brought there and held.
    Ready,
    On,
    Over,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mate {
    pub net: u16,
    pub name: String,
}

/// One bag or more on the ground.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dropped {
    pub at: [f32; 3],
    pub money: i64,
}

/// How it ended, for one player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Result_ {
    pub won: bool,
    /// Theirs of it, on their account by now; 0 in a trial.
    pub mine: i64,
    /// Why it ended before its time.
    pub why: Option<String>,
}

/// Everything the game of who plays shows. Times are what is left, in milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Play {
    /// A trial by an administrator: nobody gains anything.
    pub trial: bool,
    pub phase: Phase,
    pub left: u64,
    pub team: Team,
    /// Those of the player's team, without the player; nobody else is shown.
    pub mates: Vec<Mate>,
    pub them: usize,
    pub map: String,
    pub zone: Vec<[f32; 3]>,
    pub money: i64,
    /// The places of the money, and what is left at each.
    pub loot: Vec<([f32; 3], i64)>,
    pub dropped: Vec<Dropped>,
    /// Carried by the attackers now, all together, and out for good.
    pub carried: i64,
    pub gone: i64,
    /// The way out, once it is known.
    pub out: Option<[f32; 3]>,
    /// The player's own bags.
    pub bags: usize,
    pub mine: i64,
    /// Until the player is back, dead or already back somewhere in the city.
    pub back: Option<u64>,
    /// Until the player is brought back, past the line.
    pub away: Option<u64>,
    pub result: Option<Result_>,
}

// ---- the rooms, for the phone's page (`phone/src/apps/activities`) ------------------------------
//
// Every route answers with the whole [`Lobby`] as it is then: `act.home` ({}), `act.quick` ({}: in
// a room by chance, one more if there is none), `act.make` ([`Make`]), `act.join` ([`Join`]),
// `act.leave` ({}), `act.ready` ([`Ready`]), `act.start` ([`Start`], the host's). A refusal is
// `act: ` and a sentence for the player. By itself the server says `{"push":"act"}` when a room
// the player is in changed, with a `title`, a `text` and the `room` when there is something to show
// (an invitation, the money won).

pub const HOME: &str = "act.home";
pub const QUICK: &str = "act.quick";
pub const MAKE: &str = "act.make";
pub const JOIN: &str = "act.join";
pub const LEAVE: &str = "act.leave";
pub const READY: &str = "act.ready";
pub const START: &str = "act.start";
/// What a refusal begins with.
pub const NO: &str = "act: ";

/// What a character did in all their games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Score {
    pub played: i64,
    pub won: i64,
    /// In dollars.
    pub earned: i64,
}

/// Everything the application opens on.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Lobby {
    pub score: Score,
    pub maps: Vec<MapSays>,
    /// Those one may join, the player's own not among them.
    pub rooms: Vec<RoomSays>,
    pub mine: Option<RoomSays>,
    /// They may start a trial, with any number of players.
    pub admin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapSays {
    pub id: i64,
    pub name: String,
    pub money: i64,
    pub lasts: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSays {
    pub id: u32,
    pub host: String,
    /// `None`: one by chance.
    pub map: Option<String>,
    /// Half of the places, rounded up: all that a page from before `sides` reads.
    pub size: u8,
    /// The places of the attackers and of the defenders. As many: which team is which is drawn.
    #[serde(default)]
    pub sides: [u8; 2],
    /// To anyone; else only to the group of the host.
    pub open: bool,
    pub players: Vec<Seat>,
    pub state: State,
    /// Until the game begins, or ends, in milliseconds; 0: nothing is counted.
    pub left: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Waits,
    /// Everyone is there and ready: it begins by itself.
    Soon,
    /// Who joins then is in the game at once where a team is short, else in the next one.
    Plays,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub name: String,
    pub level: u16,
    pub host: bool,
    pub me: bool,
    /// Of the player's group.
    pub mate: bool,
    /// Those who come are; after a game each says so again.
    pub ready: bool,
}

/// `act.make`: a room, with the player in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Make {
    /// Of each team; with `against`, of the attackers'.
    pub size: u8,
    /// Of the defenders'. None, or as many: which team is which is drawn.
    #[serde(default)]
    pub against: Option<u8>,
    #[serde(default)]
    pub map: Option<i64>,
    /// Anyone may join; else only those of the group.
    pub open: bool,
    /// Those of the player's group are asked to come.
    #[serde(default)]
    pub invite: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Join {
    pub room: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ready {
    pub on: bool,
}

/// Without waiting for the room to be full: one on each side at least. `trial`: an
/// administrator's, with those who are there, for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    #[serde(default)]
    pub trial: bool,
}

/// One to try things on.
#[doc(hidden)]
pub fn arena() -> Arena {
    Arena {
        id: 1,
        name: "Entrepôt".into(),
        zone: vec![[0.0, 0.0, 5.0], [100.0, 0.0, 5.0], [100.0, 80.0, 5.0], [0.0, 80.0, 5.0]],
        attack: [10.0, 10.0, 5.0, 0.0],
        defence: [80.0, 60.0, 5.0, std::f32::consts::FRAC_PI_2],
        loot: vec![[70.0, 50.0, 5.0], [75.0, 70.0, 5.0], [90.0, 65.0, 5.0]],
        outs: vec![[0.0, 40.0, 5.0], [50.0, -6.0, 5.0]],
        money: 60_001,
        lasts: 60,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_says_what_is_wrong_with_it() {
        assert_eq!(arena().check(), Ok(()));
        let bad = |f: &dyn Fn(&mut Arena)| {
            let mut a = arena();
            f(&mut a);
            a.check().unwrap_err()
        };
        assert!(bad(&|a| a.name = "  ".into()).contains("nom"));
        assert!(bad(&|a| a.zone.truncate(2)).contains("zone"));
        assert!(bad(&|a| a.attack[0] = -5.0).contains("attaquants"));
        assert!(bad(&|a| a.defence[3] = f32::NAN).contains("600"));
        assert!(bad(&|a| a.loot.clear()).contains("argent"));
        assert!(bad(&|a| a.loot[0] = [150.0, 0.0, 5.0]).contains("argent"));
        assert!(bad(&|a| a.outs.clear()).contains("sorties"));
        assert!(bad(&|a| a.outs[1][1] = -13.0).contains("bord"));
        assert!(bad(&|a| a.money = 10).contains("2 000 000"));
        assert!(bad(&|a| a.lasts = 5).contains("minutes"));
        assert!(bad(&|a| a.zone[2][0] = 5_000.0).contains("600"));
        let again: Arena = serde_json::from_str(&serde_json::to_string(&arena()).unwrap()).unwrap();
        assert_eq!(again, arena());
    }

    #[test]
    fn a_team_starts_side_by_side_without_two_at_one_place() {
        for team in [Team::Attack, Team::Defence] {
            let all: Vec<[f32; 4]> = (0..6).map(|n| arena().start(team, n)).collect();
            for (i, a) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 1.2), "{all:?}");
                assert!(arena().holds([a[0], a[1], a[2]]));
            }
        }
        // Facing north, the fourth is behind; facing west, to the east.
        assert!(arena().start(Team::Attack, 4)[1] < 10.0 - 1.3);
        assert!(arena().start(Team::Defence, 4)[0] > 80.0 + 1.3);
    }

    #[test]
    fn the_money_is_all_there_in_its_places_and_in_its_bags() {
        let piles = arena().piles();
        assert_eq!((piles.len(), piles.iter().sum::<i64>()), (3, 60_001));
        for whole in [1, 3, 4, 1_003, 20_001] {
            let (mut left, mut bags) = (whole, 0);
            while left > 0 {
                let one = Arena::bag(whole, left);
                assert!(one > 0 && one <= left);
                left -= one;
                bags += 1;
            }
            assert!(bags <= BAGS, "{whole}: {bags}");
        }
    }
}
