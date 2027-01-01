//! The activities players gather for ([`Kind`]): the heist and three others between teams, two where
//! each plays for themselves. Their maps, drawn by administrators ([`Arena`]; one serves every
//! activity it has the places for), their rules, and what the server and the games say about them.
//!
//! - Heist: the attackers steal the money kept at the defenders' place and carry it out; what is
//!   still there at the end is the defenders'.
//! - Battle: teams against each other, the last one with someone left wins.
//! - Hold: places to hold, each worth a point a second.
//! - Haul: the money in the middle is brought to one's own start, and stolen at the others'.
//! - Last: everyone against everyone, the last one left wins.
//! - Crown: one bag; who has it longest wins.
//!
//! All of it goes by the phone's lane (`seventh_proto::phone`), as JSON: what the phone's page asks
//! has routes that start with `act.` (see [`Lobby`]); the game of who plays is told the whole of [`Play`] under
//! the number [`PLAY`] each time something of it changes, and asks [`GRAB`] itself. The maps are
//! made with the homes' tools and go by their lane.

use serde::{Deserialize, Serialize};

use crate::race::RACERS;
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
/// The size of each, for who names none; and the players where each is for themselves.
pub const USUAL: u8 = 3;
pub const ALONE: std::ops::RangeInclusive<u8> = 2..=12;
pub const USUAL_ALONE: u8 = 8;
pub const MOST_TEAMS: usize = 4;
pub const LOOTS: std::ops::RangeInclusive<usize> = 1..=8;
pub const OUTS: std::ops::RangeInclusive<usize> = 1..=6;
/// The places to hold, and where teams start, or one alone.
pub const POINTS: std::ops::RangeInclusive<usize> = 1..=5;
pub const STARTS: std::ops::RangeInclusive<usize> = 2..=12;
/// Where each plays for themselves, they come back in as many places at least.
pub const ALONE_STARTS: usize = 4;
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
/// How near one holds a place, and is at their own start with the money they bring.
pub const HOLD_M: f32 = 6.0;
pub const HOME_M: f32 = 4.0;
/// Alone at a place for so long, it is theirs.
pub const TAKES_MS: u64 = 5_000;
/// How often one comes back, where that is counted.
pub const LIVES: u8 = 3;
/// What each is lent, with the rounds: a pistol and a rifle, and a vest that takes so much.
pub const ARMS: [(u32, u32); 2] = [(0x6370_1876, 60), (0x298D_4E30, 180)];
pub const VEST: f32 = 100.0;
/// Past the line for this long, one is brought back to where one's team starts.
pub const AWAY_MS: u64 = 8_000;

/// The teams of the heist, as all teams by their number; where each plays for themselves, each has
/// one of their own.
pub const ATTACK: u8 = 0;
pub const DEFENCE: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Heist,
    Battle,
    Hold,
    Haul,
    Last,
    Crown,
    /// Its rules and its maps are its own.
    Race,
}

impl Kind {
    /// Those played on an [`Arena`].
    pub const ON_MAPS: [Kind; 6] = [Kind::Heist, Kind::Battle, Kind::Hold, Kind::Haul, Kind::Last, Kind::Crown];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Heist => "Braquage",
            Kind::Battle => "Affrontement",
            Kind::Hold => "Contrôle",
            Kind::Haul => "Course au butin",
            Kind::Last => "Dernier debout",
            Kind::Crown => "Le magot",
            Kind::Race => "Course",
        }
    }

    /// Everyone for themselves.
    pub fn alone(self) -> bool {
        matches!(self, Kind::Last | Kind::Crown | Kind::Race)
    }

    /// How often each comes back; `None`: as often as they fall.
    pub fn lives(self) -> Option<u8> {
        matches!(self, Kind::Heist | Kind::Battle | Kind::Last).then_some(LIVES)
    }

    /// Everyone is lent the same weapons and a vest.
    pub fn is_armed(self) -> bool {
        self != Kind::Race
    }

    /// Nobody comes in once it goes on: they would have lives the others lost.
    pub fn is_shut(self) -> bool {
        matches!(self, Kind::Battle | Kind::Last | Kind::Race)
    }

    pub fn back_ms(self) -> u64 {
        if self == Kind::Heist { 15_000 } else { 8_000 }
    }

    /// In seconds.
    pub fn lasts(self, map: &Arena) -> u32 {
        match self {
            Kind::Heist => map.lasts,
            Kind::Battle | Kind::Last => 600,
            _ => 300,
        }
    }

    /// The places of a room for who names none.
    pub fn usual(self) -> Vec<u8> {
        if self.alone() { vec![USUAL_ALONE] } else { vec![USUAL; 2] }
    }

    /// Why a room cannot have these places.
    pub fn check_sides(self, sides: &[u8]) -> Result<(), String> {
        if self == Kind::Race {
            return if matches!(sides, [n] if RACERS.contains(n)) { Ok(()) } else { Err("de 1 à 12 pilotes".into()) };
        }
        if self.alone() {
            return if matches!(sides, [n] if ALONE.contains(n)) { Ok(()) } else { Err("de 2 à 12 joueurs".into()) };
        }
        let most = if self == Kind::Heist { 2 } else { MOST_TEAMS };
        if !(2..=most).contains(&sides.len()) {
            return Err(if most == 2 { "deux équipes".into() } else { format!("de 2 à {most} équipes") });
        }
        if sides.iter().all(|n| SIZES.contains(n)) { Ok(()) } else { Err("de 1 à 6 joueurs par équipe".into()) }
    }
}

/// A map.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Arena {
    pub id: i64,
    pub name: String,
    pub zone: Vec<[f32; 3]>,
    /// Where the first two teams start and come back: place and heading.
    pub attack: [f32; 4],
    pub defence: [f32; 4],
    /// The same of the third and the fourth, then more of them for who plays alone.
    #[serde(default)]
    pub more: Vec<[f32; 4]>,
    /// Where the money is.
    #[serde(default)]
    pub loot: Vec<[f32; 3]>,
    /// One of them, by chance, is the heist's way out.
    #[serde(default)]
    pub outs: Vec<[f32; 3]>,
    /// The places to hold.
    #[serde(default)]
    pub points: Vec<[f32; 3]>,
    pub money: i64,
    pub lasts: u32,
}

/// Whether an activity can be played on a map, for who draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playable {
    pub kind: Kind,
    pub name: String,
    /// At most; 1: each for themselves; 0: not at all.
    pub teams: u8,
    pub lacks: Option<String>,
}

impl Arena {
    fn site(&self) -> Site {
        Site { zone: self.zone.clone(), ..Site::default() }
    }

    pub fn holds(&self, at: [f32; 3]) -> bool {
        self.site().holds(at)
    }

    /// Every place to start from, the first team's first.
    pub fn starts(&self) -> Vec<[f32; 4]> {
        [self.attack, self.defence].into_iter().chain(self.more.iter().copied()).collect()
    }

    /// What it lacks for `teams` of them to play this on it.
    pub fn plays(&self, kind: Kind, teams: usize) -> Result<(), String> {
        let starts = 2 + self.more.len();
        let lacks = |what: &str| Err(format!("il manque {what}"));
        match kind {
            Kind::Race => return lacks("un circuit"),
            Kind::Heist | Kind::Haul | Kind::Crown if self.loot.is_empty() => return lacks("un tas d'argent"),
            Kind::Heist if self.outs.is_empty() => return lacks("une sortie"),
            Kind::Hold if self.points.is_empty() => return lacks("un point à tenir"),
            _ => {}
        }
        let needs = if kind.alone() { ALONE_STARTS } else { teams };
        if starts < needs { lacks(&format!("{} départ{}", needs - starts, if needs - starts > 1 { "s" } else { "" })) } else { Ok(()) }
    }

    /// The most teams it has room for; 0: it cannot be played on it.
    pub fn teams(&self, kind: Kind) -> usize {
        let most = if matches!(kind, Kind::Battle | Kind::Hold | Kind::Haul) { MOST_TEAMS } else { 2 };
        (2..=most).rev().find(|n| self.plays(kind, *n).is_ok()).unwrap_or(0)
    }

    /// Each activity of the maps, and what this one lacks for it.
    pub fn playable(&self) -> Vec<Playable> {
        let one = |k: Kind| Playable {
            kind: k,
            name: k.name().into(),
            teams: if k.alone() { self.teams(k).min(1) } else { self.teams(k) } as u8,
            lacks: self.plays(k, 2).err().map(|why| why.replacen('i', "I", 1)),
        };
        Kind::ON_MAPS.into_iter().map(one).collect()
    }

    /// Why it cannot be played, for who draws it.
    pub fn check(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MOST_NAME {
            return Err(format!("le nom a de 1 à {MOST_NAME} caractères"));
        }
        self.check_places()?;
        if self.playable().iter().all(|p| p.teams == 0) {
            return Err("aucune activité ne se joue sur cette map".into());
        }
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
        let starts = self.starts();
        let all = self.zone.iter().chain(&self.loot).chain(&self.outs).chain(&self.points).copied().chain(starts.iter().map(|s| [s[0], s[1], s[2]]));
        let from = self.zone[0];
        if all.into_iter().any(|p| !((0..3).all(|k| (p[k] - from[k]).abs() <= REACH_M))) || starts.iter().any(|s| !s[3].is_finite()) {
            return Err(format!("tout doit tenir dans {REACH_M} m"));
        }
        let site = self.site();
        for (i, at) in starts.iter().enumerate() {
            if !site.holds([at[0], at[1], at[2]]) {
                return Err(match i {
                    0 => "le départ des attaquants doit être dans la zone".into(),
                    1 => "le départ des défenseurs doit être dans la zone".into(),
                    _ => format!("le départ {} doit être dans la zone", i + 1),
                });
            }
        }
        if starts.len() > *STARTS.end() {
            return Err(format!("pas plus de {} départs", STARTS.end()));
        }
        if self.loot.len() > *LOOTS.end() {
            return Err(format!("pas plus de {} tas d'argent", LOOTS.end()));
        }
        if !self.loot.iter().all(|p| site.holds(*p)) {
            return Err("l'argent doit être dans la zone".into());
        }
        if self.points.len() > *POINTS.end() {
            return Err(format!("pas plus de {} points à tenir", POINTS.end()));
        }
        if !self.points.iter().all(|p| site.holds(*p)) {
            return Err("les points à tenir doivent être dans la zone".into());
        }
        if self.outs.len() > *OUTS.end() {
            return Err(format!("pas plus de {} sorties", OUTS.end()));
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

    /// Where the `n`th who starts at one of the [`starts`](Arena::starts) does: side by side, in
    /// rows, turned the same way.
    pub fn start(&self, which: usize, n: usize) -> [f32; 4] {
        let all = self.starts();
        let [x, y, z, turn] = all[which % all.len()];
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
    /// 1 for the first; 0: they are out of it, and it goes on.
    pub rank: u8,
    /// Theirs of it, on their account by now; 0 in a trial.
    pub mine: i64,
    /// Why it ended before its time.
    pub why: Option<String>,
}

/// Money at a place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pile {
    pub at: [f32; 3],
    pub money: i64,
    /// Kept there by this team: theirs to lose.
    pub team: Option<u8>,
}

/// A place to hold: whose it is, who is taking it, and how far they are, in hundredths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub at: [f32; 3],
    pub team: Option<u8>,
    pub by: Option<u8>,
    pub part: u8,
}

/// How a team stands, or one player where each plays for themselves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stands {
    pub team: u8,
    /// Of the one player.
    pub name: Option<String>,
    /// Those still in it, and how often they come back, all together.
    pub men: u8,
    pub lives: Option<u8>,
    /// Foes down (battle, last), points (hold), dollars (heist, haul), seconds (crown).
    pub score: i64,
}

/// Everything the game of who plays shows. Times are what is left, in milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub kind: Kind,
    /// A trial by an administrator: nobody gains anything.
    pub trial: bool,
    pub phase: Phase,
    pub left: u64,
    pub team: u8,
    /// Those of the player's team, without the player; nobody else is shown.
    pub mates: Vec<Mate>,
    pub board: Vec<Stands>,
    pub map: String,
    /// Nobody goes past its line, but at the way out.
    pub zone: Vec<[f32; 3]>,
    pub money: i64,
    /// What one place of it had at first.
    pub pile: i64,
    /// Where the player's team starts, and brings its money in the haul.
    pub home: Option<[f32; 3]>,
    /// The piles of money that are left.
    pub loot: Vec<Pile>,
    pub points: Vec<Point>,
    pub dropped: Vec<Dropped>,
    /// Carried by the attackers now, all together, and out for good.
    pub carried: i64,
    pub gone: i64,
    /// The way out, once it is known.
    pub out: Option<[f32; 3]>,
    /// Who has the one bag of the crown; on the ground it is among the `dropped`.
    pub holder: Option<u16>,
    /// The player's own bags.
    pub bags: usize,
    pub mine: i64,
    /// How often the player still comes back, where that is counted.
    pub lives: Option<u8>,
    pub kills: u16,
    /// Until the player is back, dead or already back somewhere in the city.
    pub back: Option<u64>,
    /// Until the player is brought back, past the line.
    pub away: Option<u64>,
    pub result: Option<Result_>,
}

// ---- the rooms, for the phone's page (`phone/src/apps/activities`) ------------------------------
//
// Every route answers with the whole [`Lobby`] as it is then: `act.home` ({}), `act.quick`
// ([`Quick`]: in a room by chance, one more if there is none), `act.make` ([`Make`]), `act.join` ([`Join`]),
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
    /// How many tracks there are to race on; the page of the races has them.
    #[serde(default)]
    pub tracks: usize,
    /// They may start a trial, with any number of players.
    pub admin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapSays {
    pub id: i64,
    pub name: String,
    pub money: i64,
    pub lasts: u32,
    /// What can be played on it, and the most teams.
    pub plays: Vec<(Kind, u8)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSays {
    pub id: u32,
    pub kind: Kind,
    pub host: String,
    /// `None`: one by chance.
    pub map: Option<String>,
    /// The places of each team, the attackers' first. As many: which team is which is drawn. Only
    /// one where each plays for themselves: of everyone.
    pub sides: Vec<u8>,
    /// To anyone; else only to the group of the host.
    pub open: bool,
    /// What is raced, where it is one; `map` is then the track's name.
    #[serde(default)]
    pub race: Option<crate::race::SetupSays>,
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
    #[serde(default)]
    pub kind: Kind,
    /// As [`RoomSays::sides`].
    pub sides: Vec<u8>,
    #[serde(default)]
    pub map: Option<i64>,
    /// Anyone may join; else only those of the group.
    pub open: bool,
    /// Those of the player's group are asked to come.
    #[serde(default)]
    pub invite: bool,
    /// Of a race: what its host picked.
    #[serde(default)]
    pub race: Option<crate::race::Setup>,
}

/// `None`: any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Quick {
    #[serde(default)]
    pub kind: Option<Kind>,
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

/// The wall nobody sees, on the line of the zone: where who went through it is put back, a little
/// inside. It is open around the way out, once that is known.
pub fn walled(zone: &[[f32; 3]], out: Option<[f32; 3]>, at: [f32; 3]) -> Option<[f32; 2]> {
    const INSIDE_M: f32 = 0.05;
    let n = zone.len();
    let sides = || (0..n).map(|i| (zone[i], zone[(i + 1) % n]));
    let crosses = |(a, b): &([f32; 3], [f32; 3])| (a[1] > at[1]) != (b[1] > at[1]) && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0];
    let gate = PAST_M + OUT_M;
    let to_out = out.map(|o| [at[0] - o[0], at[1] - o[1]]);
    if n < 3 || sides().filter(crosses).count() % 2 == 1 || to_out.is_some_and(|d| d[0].hypot(d[1]) <= gate) {
        return None;
    }
    let on = |(a, b): ([f32; 3], [f32; 3])| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(0.01)).clamp(0.0, 1.0);
        [a[0] + d[0] * t, a[1] + d[1] * t]
    };
    let round = to_out.zip(out).map(|(d, o)| [0, 1].map(|k| o[k] + d[k] / d[0].hypot(d[1]) * gate));
    let far = |p: &[f32; 2]| (p[0] - at[0]).hypot(p[1] - at[1]);
    let p = sides().map(on).chain(round).min_by(|a, b| far(a).total_cmp(&far(b)))?;
    let d = far(&p).max(1e-4);
    Some([0, 1].map(|k| p[k] + (p[k] - at[k]) / d * INSIDE_M))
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
        more: vec![[10.0, 70.0, 5.0, 0.0], [90.0, 10.0, 5.0, 0.0]],
        points: vec![[30.0, 40.0, 5.0], [60.0, 30.0, 5.0]],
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
        assert!(bad(&|a| a.more[1][0] = -5.0).contains("départ 4"));
        assert!(bad(&|a| a.points[0][0] = -5.0).contains("points"));
        assert!(bad(&|a| a.loot[0] = [150.0, 0.0, 5.0]).contains("argent"));
        assert!(bad(&|a| a.outs[1][1] = -13.0).contains("bord"));
        assert!(bad(&|a| a.money = 10).contains("2 000 000"));
        assert!(bad(&|a| a.lasts = 5).contains("minutes"));
        assert!(bad(&|a| a.zone[2][0] = 5_000.0).contains("600"));
        let again: Arena = serde_json::from_str(&serde_json::to_string(&arena()).unwrap()).unwrap();
        assert_eq!(again, arena());
    }

    #[test]
    fn a_team_starts_side_by_side_without_two_at_one_place() {
        for team in 0..4 {
            let all: Vec<[f32; 4]> = (0..6).map(|n| arena().start(team, n)).collect();
            for (i, a) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 1.2), "{all:?}");
                assert!(arena().holds([a[0], a[1], a[2]]));
            }
        }
        // Facing north, the fourth is behind; facing west, to the east.
        assert!(arena().start(0, 4)[1] < 10.0 - 1.3);
        assert!(arena().start(1, 4)[0] > 80.0 + 1.3);
    }

    #[test]
    fn a_map_is_played_as_far_as_it_has_the_places() {
        let a = arena();
        for kind in Kind::ON_MAPS {
            assert_eq!(a.plays(kind, 2), Ok(()), "{kind:?}");
        }
        assert_eq!((a.teams(Kind::Battle), a.teams(Kind::Heist), a.teams(Kind::Race)), (4, 2, 0));
        // One from before the others: a zone, two starts, money and ways out.
        let old: Arena = serde_json::from_value({
            let mut v = serde_json::to_value(&a).unwrap();
            v.as_object_mut().unwrap().retain(|k, _| k != "more" && k != "points");
            v
        })
        .unwrap();
        assert_eq!(old.check(), Ok(()));
        let can: Vec<Kind> = Kind::ON_MAPS.into_iter().filter(|k| old.teams(*k) > 0).collect();
        assert_eq!(can, [Kind::Heist, Kind::Battle, Kind::Haul]);
        assert_eq!(old.plays(Kind::Last, 1).unwrap_err(), "il manque 2 départs");
        assert!(old.plays(Kind::Battle, 3).unwrap_err().contains("1 départ"));
        let bare = Arena { loot: vec![], outs: vec![], ..old };
        assert!(bare.check().is_ok() && bare.plays(Kind::Heist, 2).is_err() && bare.plays(Kind::Battle, 2).is_ok());
    }

    #[test]
    fn a_room_has_the_teams_its_activity_takes() {
        for (kind, good, bad) in [
            (Kind::Heist, vec![6, 1], vec![3, 3, 3]),
            (Kind::Battle, vec![2, 2, 2, 2], vec![7, 1]),
            (Kind::Hold, vec![1, 6, 3], vec![3]),
            (Kind::Last, vec![12], vec![3, 3]),
            (Kind::Crown, vec![2], vec![1]),
            (Kind::Race, vec![1], vec![13]),
        ] {
            assert!(kind.check_sides(&good).is_ok() && kind.check_sides(&bad).is_err() && kind.check_sides(&kind.usual()).is_ok(), "{kind:?}");
        }
        assert!(Kind::Battle.check_sides(&[1; 5]).is_err() && Kind::Haul.check_sides(&[0, 2]).is_err());
    }

    #[test]
    fn the_wall_stops_everyone_everywhere_but_at_the_way_out() {
        let zone = arena().zone;
        let z = 5.0;
        assert_eq!(walled(&zone, None, [50.0, 40.0, 900.0]), None);
        let p = walled(&zone, None, [50.0, -0.3, z]).unwrap();
        assert!((p[0] - 50.0).abs() < 1e-3 && (0.0..0.1).contains(&p[1]), "{p:?}");
        let p = walled(&zone, None, [103.0, 84.0, z]).unwrap();
        assert!(p[0] < 100.0 && p[1] < 80.0 && p[0] > 99.9, "a corner: {p:?}");
        // Where it is put back, it is inside, all along the line.
        for i in 0..60 {
            let (s, c) = (i as f32 * 0.1).sin_cos();
            let p = walled(&zone, None, [50.0 + 90.0 * c, 40.0 + 90.0 * s, z]).unwrap();
            assert_eq!(walled(&zone, None, [p[0], p[1], z]), None, "{i}");
        }
        // The way out is six metres past the line: one goes there, and no further.
        let out = Some(arena().outs[1]);
        assert!(walled(&zone, None, [50.0, -6.0, z]).is_some() && walled(&zone, out, [50.0, -6.0, z]).is_none());
        assert!(walled(&zone, out, [50.0, -25.0, z]).is_some_and(|p| (-21.0..-20.9).contains(&p[1])));
        assert!(walled(&zone, out, [90.0, -2.0, z]).is_some());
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
