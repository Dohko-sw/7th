//! The race, an activity each plays for themselves: 1 to 12 cars on a track, through its gates in
//! their order, as many laps as its host says. Its tracks, drawn by administrators ([`Track`]), its
//! rules, and what the server and the games say about it.
//!
//! All of it goes by the phone's lane (`seventh_proto::phone`), as JSON, as the heist's does: what
//! the phone's page asks has routes that start with `act.race.`; the game of a racer is told the
//! whole of [`Play`] under [`RACE`] when the race is made and when its car is known, and [`Now`]
//! under [`NOW`] each time something of it changes. The tracks are made with the homes' tools and go
//! by their lane.
//!
//! What a race *is* (the rooms, who may join) is not here: a room holds a [`Setup`] and the server's
//! `core::race` plays it.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::talk::MOST_NAME;
use crate::vehicles;

/// All the tracks, for an administrator: answers with `Vec<Track>`.
pub const TRACKS: &str = "tracks";
/// A [`Track`], new with an id of 0: answers with all of them.
pub const TRACK_PUT: &str = "track.put";
/// [`crate::talk::Id`]: answers with those that are left.
pub const TRACK_DROP: &str = "track.drop";

/// The numbers of what the server says by itself to the game of a racer, as
/// [`crate::heist::PLAY`]: a [`Play`], or `null` once it is over; and a [`Now`].
pub const RACE: u32 = 0x5900_0000;
pub const NOW: u32 = 0x5A00_0000;

/// Nothing asked; answers [`Paddock`].
pub const HOME: &str = "act.race.home";
/// Nothing asked; answers a list of [`ClassSays`]: always the same, asked once.
pub const LIST: &str = "act.race.list";
/// [`Pick`]: the car one comes with from now on; answers [`Paddock`].
pub const CAR: &str = "act.race.car";
/// The game of a racer: back at the last gate. Answers [`Back`].
pub const BACK: &str = "act.race.back";

pub const MOST_TRACKS: usize = 40;
pub const RACERS: std::ops::RangeInclusive<u8> = 1..=12;
/// Gates one draws, without the line of a circuit.
pub const GATES: std::ops::RangeInclusive<usize> = 2..=60;
/// How wide one is, in metres.
pub const WIDE: std::ops::RangeInclusive<f32> = 6.0..=60.0;
pub const USUAL_WIDE: f32 = 16.0;
pub const LAPS: std::ops::RangeInclusive<u8> = 1..=20;
pub const USUAL_LAPS: u8 = 3;
/// What there is to win on a track, all places together.
pub const PRIZE: std::ops::RangeInclusive<i64> = 0..=500_000;
pub const USUAL_PRIZE: i64 = 10_000;
/// Two gates that follow each other, and the whole way of a lap, in metres.
pub const APART_M: f32 = 15.0;
pub const LONG_M: std::ops::RangeInclusive<f32> = 200.0..=40_000.0;
/// The world is not wider.
const WORLD_M: f32 = 50_000.0;
/// The line of a circuit is this far ahead of the first car.
const LINE_M: f32 = 6.0;
/// One is through a gate beside it by half a car, and on its storey.
const BESIDE_M: f32 = 1.5;
const HIGH_M: f32 = 7.0;
/// The places of the grid: two side by side, the second a little behind, then the next two.
const SIDE_M: f32 = 2.1;
const ROW_M: f32 = 9.0;
const BEHIND_M: f32 = 3.0;

/// The count before it begins, once everyone is there.
pub const COUNT_MS: u64 = 5_000;
/// Once the first is in, the others have so long, or half of what the first took if that is more.
pub const AFTER_MS: std::ops::RangeInclusive<u64> = 45_000..=180_000;
/// Between two returns to the last gate.
pub const BACK_MS: u64 = 3_000;
/// Nobody hits who was just put back.
pub const GHOST_MS: u64 = 3_500;
/// The key is held so long for it.
pub const HOLD_MS: u64 = 900;

/// What one drives through.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Gate {
    /// Its middle, on the ground.
    pub at: [f32; 3],
    /// The way one goes through it, as a heading: 0 is along y, and it turns to the left.
    pub turn: f32,
    pub wide: f32,
}

impl Gate {
    fn ahead(&self) -> [f32; 2] {
        let (s, c) = self.turn.sin_cos();
        [-s, c]
    }

    /// How far past it a place is, and how far to its right.
    fn of(&self, p: [f32; 3]) -> (f32, f32) {
        let (d, [x, y]) = ([p[0] - self.at[0], p[1] - self.at[1]], self.ahead());
        (d[0] * x + d[1] * y, d[0] * y - d[1] * x)
    }

    /// Whether who went straight from `a` to `b` went through it, either way: which part of the
    /// way was behind them then, 0 to 1. However far apart the two are, none is missed.
    pub fn crossed(&self, a: [f32; 3], b: [f32; 3]) -> Option<f32> {
        let ((from, _), (to, _)) = (self.of(a), self.of(b));
        if (from < 0.0) == (to < 0.0) {
            return None;
        }
        let part = (from / (from - to)).clamp(0.0, 1.0);
        let at = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * part);
        let beside = self.of(at).1.abs() <= self.wide * 0.5 + BESIDE_M;
        (beside && (at[2] - self.at[2]).abs() <= HIGH_M).then_some(part)
    }

    /// Both its ends, the left one first.
    pub fn ends(&self) -> [[f32; 3]; 2] {
        let ([x, y], h) = (self.ahead(), self.wide * 0.5);
        [-h, h].map(|r| [self.at[0] + y * r, self.at[1] - x * r, self.at[2]])
    }
}

/// A track, as it is drawn.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Track {
    pub id: i64,
    pub name: String,
    /// The front of the first car's place, and its heading: the others are behind.
    pub start: [f32; 4],
    /// In the order they are driven through. Of a circuit, the line at the start comes after the
    /// last; else the last is the finish.
    pub gates: Vec<Gate>,
    /// A circuit: one comes back to the start, for another lap or the finish.
    pub closed: bool,
    /// The most laps its host may ask for.
    pub laps: u8,
    pub prize: i64,
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Track {
    fn first(&self) -> [f32; 3] {
        [self.start[0], self.start[1], self.start[2]]
    }

    /// The line of a circuit, as wide as its first gate.
    fn line(&self) -> Gate {
        let [x, y, z, turn] = self.start;
        let mut g = Gate { at: [x, y, z], turn, wide: self.gates.first().map_or(USUAL_WIDE, |g| g.wide) };
        let [ax, ay] = g.ahead();
        (g.at[0], g.at[1]) = (x + ax * LINE_M, y + ay * LINE_M);
        g
    }

    /// All there is to drive through in one lap: the last is the line, or the finish.
    pub fn lap(&self) -> Vec<Gate> {
        let mut all = self.gates.clone();
        all.extend(self.closed.then(|| self.line()));
        all
    }

    /// The way of one lap from gate to gate, in metres.
    pub fn long(&self) -> f32 {
        let mut from = self.first();
        self.lap().iter().map(|g| flat(std::mem::replace(&mut from, g.at), g.at)).sum()
    }

    /// Laps of a race here, for a host who asks for so many.
    pub fn laps_of(&self, asked: u8) -> u8 {
        if self.closed { asked.clamp(1, self.laps.max(1)) } else { 1 }
    }

    /// Where the `n`th car starts, from 0: two abreast, none in another.
    pub fn place(&self, n: usize) -> [f32; 4] {
        let [x, y, z, turn] = self.start;
        let (s, c) = turn.sin_cos();
        let right = if n.is_multiple_of(2) { -SIDE_M } else { SIDE_M };
        let back = (n / 2) as f32 * ROW_M + (n % 2) as f32 * BEHIND_M;
        [x + c * right + s * back, y + s * right - c * back, z, turn]
    }

    /// Why it cannot be raced on, for who draws it.
    pub fn check(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MOST_NAME {
            return Err(format!("le nom a de 1 à {MOST_NAME} caractères"));
        }
        self.check_way()?;
        if !LAPS.contains(&self.laps) {
            return Err(format!("de {} à {} tours", LAPS.start(), LAPS.end()));
        }
        if !PRIZE.contains(&self.prize) {
            return Err("les gains vont de 0 à 500 000 $".into());
        }
        Ok(())
    }

    pub fn check_way(&self) -> Result<(), String> {
        if !GATES.contains(&self.gates.len()) {
            return Err(format!("il faut de {} à {} points de passage", GATES.start(), GATES.end()));
        }
        let fine = |p: &[f32]| p.iter().all(|v| v.is_finite() && v.abs() <= WORLD_M);
        if !fine(&self.start) || !self.gates.iter().all(|g| fine(&g.at) && g.turn.is_finite()) {
            return Err("un point est hors de la ville".into());
        }
        if !self.gates.iter().all(|g| WIDE.contains(&g.wide)) {
            return Err(format!("un passage a de {} à {} m de large", WIDE.start(), WIDE.end()));
        }
        let mut from = self.first();
        for (i, g) in self.lap().iter().enumerate() {
            if flat(std::mem::replace(&mut from, g.at), g.at) < APART_M {
                return Err(match i {
                    0 => "le premier passage est trop près du départ".into(),
                    i if i == self.gates.len() => "le dernier passage est trop près du départ".into(),
                    i => format!("les passages {i} et {} sont trop près l'un de l'autre", i + 1),
                });
            }
        }
        if !LONG_M.contains(&self.long()) {
            return Err(format!("le parcours fait de {} m à {} km", LONG_M.start(), LONG_M.end() / 1_000.0));
        }
        Ok(())
    }

    /// Its way from above, for a small picture of it: from the start, in metres, the north to +y.
    pub fn shape(&self) -> Vec<[i32; 2]> {
        let from = self.first();
        let to = |p: [f32; 3]| [(p[0] - from[0]).round() as i32, (p[1] - from[1]).round() as i32];
        std::iter::once(from).chain(self.lap().iter().map(|g| g.at)).map(to).collect()
    }
}

/// Of `place`, from 0, among `racers` who started: one alone wins nothing, and it is all there from
/// four on.
pub fn prize(total: i64, racers: usize, place: usize) -> i64 {
    let shares: &[i64] = if racers == 2 { &[70, 30] } else { &[50, 30, 20] };
    let part = [0, 0, 50, 75, 100][racers.min(4)];
    shares.get(place).filter(|_| place < racers).map_or(0, |s| total * part / 100 * s / 100)
}

/// A category of vehicles: the dealer's, without his bicycles among the motorcycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// Anything of the others.
    #[default]
    Open,
    Sedans,
    Suvs,
    Sports,
    Supers,
    Muscle,
    Classics,
    Offroad,
    Bikes,
    Cycles,
    Vans,
}

/// A bicycle costs less than any motorcycle.
const CYCLE: i64 = 3_000;

impl Class {
    pub const ALL: [Class; 11] = [
        Class::Open,
        Class::Sedans,
        Class::Suvs,
        Class::Sports,
        Class::Supers,
        Class::Muscle,
        Class::Classics,
        Class::Offroad,
        Class::Bikes,
        Class::Cycles,
        Class::Vans,
    ];

    /// As the player reads it, and the dealer's name for it.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Class::Open => ("Toutes catégories", ""),
            Class::Sedans => ("Coupés et berlines", "Coupés et berlines"),
            Class::Suvs => ("SUV et pick-up", "SUV et pick-up"),
            Class::Sports => ("Sportives", "Sportives"),
            Class::Supers => ("Supercars", "Supercars"),
            Class::Muscle => ("Muscle cars", "Muscle cars"),
            Class::Classics => ("Classiques", "Classiques"),
            Class::Offroad => ("Tout-terrain", "Tout-terrain"),
            Class::Bikes => ("Motos", "Motos et vélos"),
            Class::Cycles => ("Vélos", "Motos et vélos"),
            Class::Vans => ("Vans", "Vans"),
        }
    }

    pub fn name(self) -> &'static str {
        self.names().0
    }

    /// The one a vehicle is of; None: it does not race.
    pub fn of(model: u64) -> Option<Class> {
        static ALL: OnceLock<std::collections::HashMap<u64, Class>> = OnceLock::new();
        let all = ALL.get_or_init(|| {
            let class = |dealer: &str| Class::ALL.into_iter().find(|c| *c != Class::Open && c.names().1 == dealer);
            let others = vehicles::all().into_iter().filter_map(|(model, _, dealer)| Some((model, class(dealer)?)));
            // What the dealer does not sell of these is no thing to race on.
            let mut all: std::collections::HashMap<_, _> = others.filter(|(_, c)| *c != Class::Bikes).collect();
            // Some are in two categories: his counts.
            for sold in vehicles::sold() {
                let Some(c) = class(&sold.name) else { continue };
                all.extend(sold.cars.iter().map(|m| (m.id, if c == Class::Bikes && m.price < CYCLE { Class::Cycles } else { c })));
            }
            all
        });
        all.get(&model).copied()
    }

    /// Whether a vehicle may race in it.
    pub fn holds(self, model: u64) -> bool {
        Class::of(model).is_some_and(|c| self == Class::Open || self == c)
    }

    /// Those one rents for it, the cheapest first.
    pub fn rents(self) -> Vec<&'static crate::dealer::Model> {
        let mut all: Vec<_> = vehicles::sold().iter().flat_map(|c| &c.cars).filter(|m| self.holds(m.id)).collect();
        all.sort_by_key(|m| m.price);
        all
    }

    /// The one lent, for nothing, to whoever has no other: the cheapest. Among all of them it is
    /// one of the cars.
    pub fn lent(self) -> u64 {
        let of = if self == Class::Open { Class::Sedans } else { self };
        of.rents().first().map_or(0, |m| m.id)
    }
}

/// What a vehicle costs for one race.
pub fn rent(model: u64) -> Option<i64> {
    Some((vehicles::find(model)?.price / 50).clamp(50, 12_000) / 10 * 10)
}

/// What the host of a room picks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    /// None: one by chance.
    #[serde(default)]
    pub track: Option<i64>,
    #[serde(default)]
    pub class: Class,
    /// Of a circuit; the track may allow fewer.
    #[serde(default = "usual_laps")]
    pub laps: u8,
    /// What one may come with. Whoever has neither is lent a car.
    #[serde(default = "yes")]
    pub rent: bool,
    #[serde(default = "yes")]
    pub own: bool,
    /// The cars hit each other; else they go through each other all the way.
    #[serde(default)]
    pub solid: bool,
}

fn yes() -> bool {
    true
}

fn usual_laps() -> u8 {
    USUAL_LAPS
}

impl Default for Setup {
    fn default() -> Setup {
        Setup { track: None, class: Class::Open, laps: USUAL_LAPS, rent: true, own: true, solid: false }
    }
}

impl Setup {
    /// Why no room can be made with it, for its host.
    pub fn check(&self, tracks: &[Track]) -> Result<(), String> {
        if tracks.is_empty() {
            return Err("aucun circuit pour l'instant".into());
        }
        if self.track.is_some_and(|id| !tracks.iter().any(|t| t.id == id)) {
            return Err("ce circuit n'existe plus".into());
        }
        if !LAPS.contains(&self.laps) {
            return Err(format!("de {} à {} tours", LAPS.start(), LAPS.end()));
        }
        Ok(())
    }

    /// For those who look at the room.
    pub fn says(&self, tracks: &[Track]) -> SetupSays {
        let t = tracks.iter().find(|t| Some(t.id) == self.track);
        SetupSays {
            track: t.map(|t| t.name.clone()),
            id: t.map(|t| t.id),
            closed: t.is_some_and(|t| t.closed),
            long: t.map_or(0, |t| t.long() as u32),
            laps: t.map_or(self.laps, |t| t.laps_of(self.laps)),
            prize: t.map_or(0, |t| t.prize),
            class: self.class,
            class_name: self.class.name().into(),
            rent: self.rent,
            own: self.own,
            solid: self.solid,
        }
    }

    /// Whether one comes with this; else one is lent a car.
    pub fn takes(&self, pick: &Pick, model: u64) -> bool {
        self.class.holds(model)
            && match pick {
                Pick::Lent => true,
                Pick::Rent { .. } => self.rent,
                Pick::Own { .. } => self.own,
            }
    }
}

/// A [`Setup`], as a page shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetupSays {
    /// None: one by chance.
    pub track: Option<String>,
    pub id: Option<i64>,
    pub closed: bool,
    /// Of one lap, in metres; 0: not known yet.
    pub long: u32,
    pub laps: u8,
    pub prize: i64,
    pub class: Class,
    pub class_name: String,
    pub rent: bool,
    pub own: bool,
    pub solid: bool,
}

/// What a player comes with. It is theirs from race to race; where it may not race they are lent a
/// car.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "with", rename_all = "snake_case")]
pub enum Pick {
    /// The cheapest of the category, for nothing.
    #[default]
    Lent,
    /// Paid when the race is made, given back if it does not start.
    Rent {
        #[serde(with = "crate::plan::key")]
        model: u64,
        /// By card, else in cash.
        #[serde(default)]
        card: bool,
    },
    /// One in their name: [`crate::dealer::Owned::id`]. What they race is a copy of it: nothing
    /// happens to theirs.
    Own { id: i64 },
}

/// Everything the page of the races opens on.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Paddock {
    pub money: i64,
    pub bank: i64,
    pub tracks: Vec<TrackSays>,
    /// Theirs that can race.
    pub cars: Vec<Own>,
    pub pick: Pick,
    /// Of the picked one; none when it is lent.
    pub pick_name: Option<String>,
    pub pick_class: Option<Class>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackSays {
    pub id: i64,
    pub name: String,
    pub long: u32,
    pub gates: usize,
    pub closed: bool,
    pub laps: u8,
    pub prize: i64,
    /// [`Track::shape`].
    pub shape: Vec<[i32; 2]>,
    /// The fastest there, one time each: a lap of a circuit, else the whole way.
    pub best: Vec<Time>,
    pub mine: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Time {
    pub name: String,
    pub ms: u32,
    pub car: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Own {
    pub id: i64,
    #[serde(with = "crate::plan::key")]
    pub model: u64,
    pub name: String,
    pub class: Class,
}

/// A category, and what one rents for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassSays {
    pub class: Class,
    pub name: String,
    pub cars: Vec<Rental>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rental {
    #[serde(with = "crate::plan::key")]
    pub model: u64,
    pub name: String,
    pub price: i64,
}

/// [`LIST`]: without [`Class::Open`]'s cars, which are all the others'.
pub fn list() -> Vec<ClassSays> {
    let cars = |c: Class| match c {
        Class::Open => vec![],
        c => c.rents().into_iter().filter_map(|m| Some(Rental { model: m.id, name: m.name.clone(), price: rent(m.id)? })).collect(),
    };
    Class::ALL.into_iter().map(|class| ClassSays { class, name: class.name().into(), cars: cars(class) }).collect()
}

// ---- the game of a racer ------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Everyone is brought there, sits in their car, and is held.
    Ready,
    /// The moment it begins is known: [`Now::go`].
    Count,
    On,
    Over,
}

/// The car one is given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ride {
    #[serde(with = "crate::plan::key")]
    pub model: u64,
    pub name: String,
    /// The variant of it; None: as the game makes it.
    pub look: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Racer {
    pub net: u16,
    pub name: String,
}

/// What does not change of a race, for one racer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Play {
    /// A trial by an administrator: nobody gains anything.
    pub trial: bool,
    pub track: String,
    pub class: String,
    /// Of one lap, [`Track::lap`].
    pub gates: Vec<Gate>,
    pub closed: bool,
    pub laps: u8,
    pub solid: bool,
    pub prize: i64,
    /// Theirs, and the player's own place among them.
    pub racers: Vec<Racer>,
    pub me: u8,
    /// Where the player's car stands at the start.
    pub grid: [f32; 4],
    /// None: it is being paid for or looked for.
    pub car: Option<Ride>,
    /// The fastest here ([`TrackSays::best`]), and the player's own.
    pub record: Option<Time>,
    pub mine: Option<u32>,
}

impl Play {
    /// Gates in all, all laps together.
    pub fn whole(&self) -> u32 {
        self.gates.len() as u32 * u32::from(self.laps)
    }

    /// The gate after so many; None: one is in.
    pub fn next(&self, passed: u32) -> Option<&Gate> {
        (passed < self.whole()).then(|| &self.gates[passed as usize % self.gates.len()])
    }

    /// The lap one is in, from 1.
    pub fn lap(&self, passed: u32) -> u8 {
        ((passed / self.gates.len().max(1) as u32) as u8 + 1).min(self.laps)
    }

    /// Where one is put back after so many gates.
    pub fn back(&self, passed: u32) -> [f32; 4] {
        match passed.checked_sub(1).and_then(|n| self.gates.get(n as usize % self.gates.len())) {
            Some(g) => [g.at[0], g.at[1], g.at[2], g.turn],
            None => self.grid,
        }
    }

    /// How much of the whole way is done, 0 to 1, for someone at `at` who passed so many.
    pub fn done(&self, passed: u32, at: [f32; 3]) -> f32 {
        let from = |i: usize| match i {
            0 if self.closed => self.gates[self.gates.len() - 1].at,
            0 => [self.grid[0], self.grid[1], self.grid[2]],
            i => self.gates[i - 1].at,
        };
        let leg = |i: usize| flat(from(i), self.gates[i].at);
        let lap: f32 = (0..self.gates.len()).map(leg).sum();
        let Some(next) = self.next(passed) else { return 1.0 };
        let i = passed as usize % self.gates.len();
        let here = (leg(i) - flat(at, next.at)).clamp(0.0, leg(i));
        let laps = (passed as usize / self.gates.len()) as f32;
        ((laps * lap + (0..i).map(leg).sum::<f32>() + here) / (lap * f32::from(self.laps)).max(1.0)).clamp(0.0, 1.0)
    }
}

/// One line of the standing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// In [`Play::racers`].
    pub n: u8,
    pub passed: u32,
    /// Their time, once they are in.
    pub ms: Option<u32>,
    /// They left, or the time was over.
    pub out: bool,
}

/// What changes of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Now {
    pub phase: Phase,
    /// On the clock all games share: when it begins, or began. The cars are held until then.
    pub go: Option<u32>,
    /// Until those still racing are out, or everyone is back, in milliseconds.
    pub left: Option<u64>,
    /// The gates the player went through, and the time of each of their laps.
    pub passed: u32,
    pub laps: Vec<u32>,
    /// The first first.
    pub rows: Vec<Row>,
    pub result: Option<Result_>,
}

impl Now {
    /// The place of a racer, from 1.
    pub fn place(&self, n: u8) -> usize {
        self.rows.iter().position(|r| r.n == n).map_or(self.rows.len(), |i| i + 1)
    }
}

/// How it ended, for one racer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Result_ {
    /// From 1; None: not in.
    pub place: Option<u8>,
    pub ms: Option<u32>,
    pub best_lap: Option<u32>,
    /// On their account by now; 0 in a trial.
    pub money: i64,
    /// It is the fastest there ever was here; or only the player's own.
    pub record: bool,
    pub own_best: bool,
}

/// Where a racer is put back by their own game.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Back {
    pub at: [f32; 4],
}

/// One to try things on: 400 m long and 100 wide, the start in the middle of its west side,
/// to the north.
#[doc(hidden)]
pub fn track() -> Track {
    let gate = |x: f32, y: f32, deg: f32| Gate { at: [x, y, 5.0], turn: deg.to_radians(), wide: 16.0 };
    Track {
        id: 1,
        name: "Anneau du port".into(),
        start: [0.0, 200.0, 5.0, 0.0],
        gates: vec![gate(0.0, 380.0, 0.0), gate(100.0, 380.0, 180.0), gate(100.0, 20.0, 180.0), gate(0.0, 20.0, 0.0)],
        closed: true,
        laps: 5,
        prize: 10_000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(t: &Track, laps: u8) -> Play {
        Play {
            trial: false,
            track: t.name.clone(),
            class: Class::Open.name().into(),
            gates: t.lap(),
            closed: t.closed,
            laps,
            solid: false,
            prize: t.prize,
            racers: vec![],
            me: 0,
            grid: t.place(0),
            car: None,
            record: None,
            mine: None,
        }
    }

    #[test]
    fn a_track_says_what_is_wrong_with_it() {
        assert_eq!(track().check(), Ok(()));
        let bad = |f: &dyn Fn(&mut Track)| {
            let mut t = track();
            f(&mut t);
            t.check().unwrap_err()
        };
        assert!(bad(&|t| t.name = " ".into()).contains("nom"));
        assert!(bad(&|t| t.gates.truncate(1)).contains("points de passage"));
        assert!(bad(&|t| t.gates[1].wide = 2.0).contains("large"));
        assert!(bad(&|t| t.gates[1].at[0] = f32::NAN).contains("hors"));
        assert!(bad(&|t| t.start[3] = f32::INFINITY).contains("hors"));
        assert!(bad(&|t| t.gates[0].at[1] = 210.0).contains("premier passage"));
        assert!(bad(&|t| t.gates[1].at = [1.0, 380.0, 5.0]).contains("passages 1 et 2"));
        assert!(bad(&|t| t.gates[3].at = [0.0, 200.0, 5.0]).contains("dernier passage"));
        assert!(bad(&|t| t.laps = 0).contains("tours"));
        assert!(bad(&|t| t.prize = -1).contains("gains"));
        let short = Track { start: [0.0; 4], gates: vec![Gate { at: [0.0, 50.0, 0.0], turn: 0.0, wide: 10.0 }, Gate { at: [0.0, 90.0, 0.0], turn: 0.0, wide: 10.0 }], closed: false, ..track() };
        assert!(short.check().unwrap_err().contains("parcours"));
        let again: Track = serde_json::from_str(&serde_json::to_string(&track()).unwrap()).unwrap();
        assert_eq!(again, track());
    }

    #[test]
    fn twelve_cars_stand_two_abreast_behind_the_line_and_none_in_another() {
        // None is longer than 7 m nor wider than 2.6 with its mirrors.
        for turn in [0.0f32, 0.7, 3.0, -2.0] {
            let t = Track { start: [50.0, -20.0, 5.0, turn], ..track() };
            let all: Vec<[f32; 4]> = (0..12).map(|n| t.place(n)).collect();
            let (s, c) = turn.sin_cos();
            for (i, a) in all.iter().enumerate() {
                for b in &all[..i] {
                    let d = [a[0] - b[0], a[1] - b[1]];
                    let (along, across) = ((-d[0] * s + d[1] * c).abs(), (d[0] * c + d[1] * s).abs());
                    assert!(along >= 7.0 || across >= 2.6, "{a:?} {b:?}");
                }
                assert!(t.line().of([a[0], a[1], a[2]]).0 <= -LINE_M + 0.01, "behind the line");
            }
        }
        // Facing north: the second is to the right of the first, a little behind.
        assert!(track().place(1)[0] > track().place(0)[0] && track().place(1)[1] < track().place(0)[1]);
    }

    #[test]
    fn no_gate_is_missed_however_fast_and_none_is_had_beside_it() {
        let g = track().gates[0];
        // 360 km/h and a pose a second: 100 m in one go, the gate at 30.
        let part = g.crossed([3.0, 350.0, 5.0], [3.0, 450.0, 5.0]).unwrap();
        assert!((part - 0.3).abs() < 1e-4);
        assert!(g.crossed([3.0, 450.0, 5.0], [3.0, 350.0, 5.0]).is_some(), "the other way too");
        assert!(g.crossed([3.0, 350.0, 5.0], [3.0, 379.0, 5.0]).is_none(), "not there yet");
        assert!(g.crossed([12.0, 350.0, 5.0], [12.0, 450.0, 5.0]).is_none(), "beside it");
        assert!(g.crossed([9.0, 350.0, 5.0], [9.0, 450.0, 5.0]).is_some(), "half a car over its end");
        assert!(g.crossed([3.0, 350.0, 25.0], [3.0, 450.0, 25.0]).is_none(), "on the bridge over it");
        // Across the corner of it, and turned.
        assert!(g.crossed([-20.0, 375.0, 5.0], [20.0, 385.0, 5.0]).is_some());
        let west = Gate { at: [0.0, 0.0, 0.0], turn: std::f32::consts::FRAC_PI_2, wide: 10.0 };
        assert!(west.crossed([5.0, 2.0, 0.0], [-5.0, 2.0, 0.0]).is_some() && west.crossed([5.0, 9.0, 0.0], [-5.0, 9.0, 0.0]).is_none());
        // Each pose ends one way and begins the next: on the line itself it is had once.
        let (a, on, b) = ([0.0, 379.0, 5.0], [0.0, 380.0, 5.0], [0.0, 381.0, 5.0]);
        assert_eq!([g.crossed(a, on), g.crossed(on, b)].iter().flatten().count(), 1);
        let ends = west.ends();
        assert!(flat(ends[0], [0.0, -5.0, 0.0]) < 1e-3 && flat(ends[1], [0.0, 5.0, 0.0]) < 1e-3, "{ends:?}");
    }

    #[test]
    fn a_circuit_ends_on_its_line_and_a_road_at_its_last_gate() {
        let t = track();
        assert_eq!((t.lap().len(), t.laps_of(9), t.laps_of(0)), (5, 5, 1));
        assert!((t.lap()[4].at[1] - 206.0).abs() < 1e-3);
        assert!((t.long() - (180.0 + 100.0 + 360.0 + 100.0 + 186.0)).abs() < 0.1);
        let road = Track { closed: false, ..track() };
        assert_eq!((road.lap().len(), road.laps_of(9)), (4, 1));
        assert_eq!((t.shape()[0], t.shape()[2], t.shape().len()), ([0, 0], [100, 180], 6));
    }

    #[test]
    fn a_racer_knows_the_next_gate_the_lap_and_how_far_they_are() {
        let p = play(&track(), 2);
        assert_eq!((p.whole(), p.lap(0), p.lap(4), p.lap(5), p.lap(10)), (10, 1, 1, 2, 2));
        assert!(p.next(5) == Some(&p.gates[0]) && p.next(9) == Some(&p.gates[4]) && p.next(10).is_none());
        assert_eq!((p.back(0), p.back(1)[1], p.back(6)[1]), (p.grid, 380.0, 380.0));
        let mut last = -1.0;
        for (passed, at) in [(0, [0.0, 200.0, 5.0]), (0, [0.0, 300.0, 5.0]), (1, [50.0, 380.0, 5.0]), (4, [0.0, 100.0, 5.0]), (5, [0.0, 300.0, 5.0]), (9, [0.0, 205.0, 5.0]), (10, [0.0; 3])] {
            let done = p.done(passed, at);
            assert!(done > last, "{passed} {at:?}: {done}");
            last = done;
        }
        assert_eq!(last, 1.0);
        assert!(p.done(0, [0.0, 200.0, 5.0]) < 0.01);
    }

    #[test]
    fn the_prize_is_shared_between_the_first_three_and_one_alone_has_none() {
        let all = |n: usize| (0..n).map(|i| prize(10_000, n, i)).collect::<Vec<_>>();
        assert_eq!(all(1), [0]);
        assert_eq!(all(2), [3_500, 1_500]);
        assert_eq!(all(3), [3_750, 2_250, 1_500]);
        assert_eq!(all(5), [5_000, 3_000, 2_000, 0, 0]);
        assert_eq!(prize(10_000, 2, 5), 0);
    }

    #[test]
    fn every_category_has_cars_to_rent_and_one_to_lend() {
        let named = |name: &str| vehicles::sold().iter().flat_map(|c| &c.cars).find(|m| m.name == name).unwrap().id;
        assert_eq!((Class::of(named("BMX")), Class::of(named("Aphid"))), (Some(Class::Cycles), Some(Class::Bikes)));
        assert_eq!((Class::of(named("Furia")), Class::of(1)), (Some(Class::Supers), None));
        assert!(Class::Open.holds(named("Furia")) && !Class::Sports.holds(named("Furia")) && !Class::Open.holds(1));
        for c in Class::ALL {
            assert!(c.rents().len() > 2 && c.holds(c.lent()), "{c:?}");
            assert!(c.rents().iter().all(|m| (50..=12_000).contains(&rent(m.id).unwrap())));
        }
        assert_eq!(Class::Open.rents().len(), vehicles::sold().iter().map(|c| c.cars.len()).sum::<usize>(), "each is of one");
        assert_eq!(Class::of(Class::Open.lent()), Some(Class::Sedans));
        let all = list();
        assert!(all[0].cars.is_empty() && all[1..].iter().all(|c| c.cars.is_sorted_by_key(|m| m.price)));
    }

    #[test]
    fn a_host_picks_what_there_is_and_who_may_come_with_what() {
        let tracks = [track()];
        assert_eq!(Setup::default().check(&tracks), Ok(()));
        assert!(Setup::default().check(&[]).unwrap_err().contains("aucun circuit"));
        assert!(Setup { track: Some(7), ..Setup::default() }.check(&tracks).unwrap_err().contains("n'existe plus"));
        assert!(Setup { laps: 0, ..Setup::default() }.check(&tracks).is_err());
        let s = Setup { track: Some(1), laps: 20, class: Class::Supers, own: false, ..Setup::default() };
        let says = s.says(&tracks);
        assert_eq!((says.track.as_deref(), says.laps, says.class_name.as_str()), (Some("Anneau du port"), 5, "Supercars"));
        let fast = Class::Supers.lent();
        assert!(s.takes(&Pick::Rent { model: fast, card: true }, fast) && !s.takes(&Pick::Own { id: 3 }, fast));
        assert!(!s.takes(&Pick::Rent { model: fast, card: true }, Class::Vans.lent()));
        // What a page leaves out is as usual.
        let plain: Setup = serde_json::from_str("{}").unwrap();
        assert_eq!(plain, Setup::default());
        let pick: Pick = serde_json::from_str(&format!(r#"{{"with":"rent","model":"{fast:016x}"}}"#)).unwrap();
        assert_eq!(pick, Pick::Rent { model: fast, card: false });
    }
}
