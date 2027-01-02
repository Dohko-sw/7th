//! What a player does at the furniture of a home: sits, sleeps, washes, dances
//! ([`seventh_house::act`] says where and with which of the game's animations).
//!
//! A home's furniture is not the game's: its animations know nothing of where a seat is, and one
//! who starts them stands on the cushion or sits beside it (seen by FasterMP and ReVIved). So the
//! body is held still, without collision, where this says; and once it sits or lies, it is moved
//! until its hips are on the seat, by where the game says they are, then forward until its back is
//! out of the seat's and its feet before what is under it. Where the seats are is felt on the objects
//! themselves ([`seventh_house::act::seat`]), a few lines a frame, the nearest first. The first use of
//! each animation at each model writes a line to the log, `online: act: ..`, with all it takes to
//! correct one that looks wrong.

use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use seventh_house::act::seat::{Found, Scan};
use seventh_house::act::{self, Does, Held, Known, Move, Room};
use seventh_house::catalogue;
use seventh_house::edit::Size;
use seventh_house::Plan;

use super::stash::floor_of;
use super::{tell, BODY_M};
use crate::natives::{Entity, Game};

/// Tags of bones, as the game counts them from their names (`SKEL_Pelvis`, `SKEL_Head`, ..).
pub(super) const HIPS: u16 = 56_200;
pub(super) const HEAD: u16 = 21_030;
pub(super) const FEET: [u16; 2] = [45_454, 33_646];
/// `SKEL_Spine4`, `SKEL_Neck0` and the two `SKEL_*_Calf`, counted the same way: not seen in the game
/// yet. One the game does not know is left out.
pub(super) const CHEST: u16 = 14_414;
pub(super) const NECK: u16 = 14_283;
pub(super) const KNEES: [u16; 2] = [55_120, 43_312];

/// The clip that looked right on furniture in the game (FasterMP), for a seat whose own does not
/// start.
const LAST_DICT: &str = "ambient@scenarios@sit@sofa@leftside@female_a@average@base";
const LAST_CLIP: &str = "base";

/// How far from a place it is offered.
const SEAT_M: f32 = 1.4;
const BED_M: f32 = 1.5;
const FLOOR_M: f32 = 1.0;
/// Someone this close to a place, and to no other more, has it.
const TAKEN_M: f32 = 0.55;
/// The same for a body that is not as high as one who stands there: it was moved off the middle of
/// the seat, which another's game can have felt where this one still guesses.
const HOLDS_M: f32 = 0.95;
const STANDING_M: f32 = 0.04;
/// Two who sat down at the same moment see each other by then.
const TOGETHER_MS: u64 = 3_000;
const LOOK_EVERY_MS: u64 = 400;

/// From the seat, or the mattress, to the middle of the hips.
const SEAT_UP_M: f32 = 0.10;
const BED_UP_M: f32 = 0.12;
/// From the floor before a seat to the seat, as the game's own are.
const SEAT_HIGH_M: f32 = 0.45;
/// Hips over ankles: more than that, one stands.
const STANDS_M: f32 = 0.72;
/// Head over hips: more than that, one does not lie.
const UPRIGHT_M: f32 = 0.5;

const CHECK_MS: u64 = 60;
const FIRST_CHECK_MS: u64 = 120;
/// The animation does not start: another way. It runs, but the body is not as it should yet.
const STARTS_MS: u64 = 900;
const SITS_MS: u64 = 4_500;
const MOVES: u8 = 24;
/// Close enough.
const FITS_M: f32 = 0.03;
const DRIFT_M: f32 = 0.02;
/// What a body is moved forward for, and by how much at most, in all and at once when it has
/// settled already; how much of the seat stays before the hips.
const SUNK_M: f32 = 0.015;
const AHEAD_M: f32 = 0.35;
const CREEP_M: f32 = 0.01;
const THIGHS_M: f32 = 0.18;
/// From each bone to the skin behind it, with clothes.
const FLESH_M: [(u16, f32); 4] = [(HIPS, 0.14), (CHEST, 0.10), (NECK, 0.07), (HEAD, 0.09)];
const HEEL_M: f32 = 0.07;
const RISES_MS: u64 = 900;
const LOG_AFTER_MS: u64 = 2_000;

/// Lines cast a frame to feel the furniture this close to the player.
const LINES: usize = 16;
const FEEL_M: f32 = 12.0;
/// Nothing was hit: it may not stand there yet.
const AGAIN_MS: u64 = 4_000;
const FEELS: u8 = 3;

const HEAL_EVERY_MS: u64 = 6_000;
/// Of the most one may have: from nothing to all of it in five minutes.
const HEAL: f32 = 0.02;
const WET_EVERY_MS: u64 = 1_000;
const CLEAN_MS: u64 = 3_000;
/// What is done once, and is over by itself.
const ONCE_MS: u64 = 5_000;
/// A glass of water, of the most one may have.
const WATER: f32 = 0.05;

/// A place at a piece of furniture, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    model: u64,
    /// Which object of its storey.
    item: usize,
    does: Does,
    moves: &'static [Move],
    /// The seat, the mattress, or where one stands.
    at: [f32; 3],
    /// Its storey, 0 the ground's, and how high the floor of it is.
    storey: usize,
    floor: f32,
    /// A ped's heading, in radians.
    facing: f32,
    room: Room,
}

impl Place {
    fn far(&self, p: [f32; 3]) -> f32 {
        (self.at[0] - p[0]).hypot(self.at[1] - p[1])
    }

    /// Where the hips go; `None`: the feet are on the floor as the animation has them.
    fn hips(&self) -> Option<[f32; 3]> {
        let up = match self.does.held() {
            Held::Seat => SEAT_UP_M,
            Held::Flat => BED_UP_M,
            Held::Low => SEAT_UP_M,
            Held::Floor => return None,
        };
        Some([self.at[0], self.at[1], self.at[2] + up])
    }

    /// The floor the animation is played from.
    fn from(&self) -> [f32; 3] {
        let down = if self.does.held() == Held::Seat { SEAT_HIGH_M } else { 0.0 };
        [self.at[0], self.at[1], self.at[2] - down]
    }

    /// Whether a body is close enough to be at it.
    fn is_by(&self, body: [f32; 3]) -> bool {
        let stands = (body[2] - self.floor - BODY_M).abs() < STANDING_M || self.does.held() == Held::Floor;
        self.far(body) < if stands { TAKEN_M } else { HOLDS_M }
    }

    /// A point as who sits there has it: how far before the seat's middle, and over it.
    fn seen(&self, p: [f32; 3]) -> [f32; 2] {
        let (d, way) = (sub(p, self.at), ahead(self.facing, 1.0));
        [d[0] * way[0] + d[1] * way[1], d[2]]
    }

    /// Seats alike enough for a body to sit in them the same way.
    fn kind(&self) -> Kind {
        let r = &self.room;
        let up = ((self.at[2] - self.floor) * 100.0).round() as i32;
        let [hips, shoulders] = r.back.unwrap_or([-99; 2]);
        [up / 4, hips / 4, shoulders / 4, r.front / 4, r.base.unwrap_or(-99) / 4]
    }

    /// Those one can do there, by their numbers.
    fn moves(&self, male: bool) -> Vec<(&'static str, u32)> {
        self.moves.iter().filter_map(|m| Some((m.name, m.of(male)?))).collect()
    }

    /// Done once: with no animation of the game's for it, it is done all the same.
    fn once(&self) -> bool {
        matches!(self.does, Does::Hands | Does::Drink | Does::Eat | Does::Cook)
    }
}

type Kind = [i32; 5];

/// How an animation is started: the first that works is kept for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    /// Where the body is, already seated or lying: nothing of standing up in the seat is seen.
    InPlace,
    /// The same with the way into it.
    Enter,
    /// The game's own way to a place. Never seen starting on a body that is held still.
    At,
    Clip,
}

impl How {
    fn all(held: Held) -> &'static [How] {
        match held {
            Held::Seat => &[How::InPlace, How::Enter, How::Clip],
            Held::Flat | Held::Low => &[How::InPlace, How::Enter],
            // The game's own people do these where they stand.
            Held::Floor => &[How::Enter, How::At],
        }
    }
}

/// What was found out of an animation: how it starts, where the body's middle is from its hips, for
/// someone who looks to the north, and how far before the middle of such a seat it sits.
#[derive(Clone, Copy, Debug)]
struct Learnt {
    how: How,
    off: [f32; 3],
    turn: f32,
    ahead: f32,
}

/// An object whose seats are being felt.
struct Feeling {
    model: u64,
    at: [f32; 3],
    turn: f32,
    size: Size,
    scan: Scan,
    /// Whatever is met within its box counts: no line met it by its model.
    any: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Starting,
    /// Being moved onto the seat.
    Settling { moves: u8 },
    There,
    /// On the way back to where one stood.
    Rising { from: [f32; 3], since: u64 },
}

/// Someone at a place.
#[derive(Debug)]
struct On {
    ped: Entity,
    place: Place,
    move_: usize,
    name: &'static str,
    hash: u32,
    how: How,
    step: Step,
    /// They came to the place, and asked for this animation, then.
    came: u64,
    since: u64,
    check: u64,
    /// Where they stood.
    back: ([f32; 3], f32),
    /// Where the body is held, and how far before the seat's middle its hips are for that.
    root: [f32; 3],
    ahead: f32,
    heading: f32,
    turned: bool,
    /// The game said it runs, and since when it does not any more.
    runs: bool,
    gone: Option<u64>,
    /// How often it was put back.
    pulls: u32,
    next: u64,
    clean: bool,
}

#[derive(Default)]
pub(super) struct Acts {
    sizes: HashMap<u64, Size>,
    /// All of the home, and the objects they are at: where each stands, and its turn in radians.
    all: Vec<Place>,
    things: Vec<(u64, [f32; 3], f32)>,
    look_at: u64,
    on: Option<On>,
    /// By animation and kind of seat, and by animation alone for the seats to come.
    learnt: HashMap<(u32, Option<Kind>), Learnt>,
    logged: HashSet<(&'static str, u64)>,
    /// What was felt of each model, the one at it, and how often nothing was there and when to
    /// feel for it again.
    felt: HashMap<u64, Found>,
    feels: Option<Feeling>,
    vain: HashMap<u64, (u8, u64)>,
}

/// What there is to say and do this frame.
pub(super) struct Around<'a> {
    pub now: u64,
    pub ped: Entity,
    pub pos: [f32; 3],
    pub plan: &'a Plan,
    /// Of the entry.
    pub floor: [f32; 3],
    /// The other players' bodies.
    pub others: Vec<(u16, [f32; 3])>,
    pub me: Option<u16>,
    /// The key was pressed, and the one that changes of position.
    pub acted: bool,
    pub other: bool,
    /// Something else is before them, this well: less is better.
    pub over: Option<f32>,
}

/// What the keys do now.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Offer {
    pub act: Option<&'static str>,
    pub change: bool,
    /// What the second key does, when it is something else than another position.
    pub also: Option<&'static str>,
    /// The key was pressed where a screen opens: for what, and at which object of which storey.
    pub opens: Option<(Does, usize, usize)>,
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// `v` turned to the left.
fn turned(v: [f32; 3], a: f32) -> [f32; 3] {
    let (sin, cos) = a.sin_cos();
    [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos, v[2]]
}

/// The heading of someone who looks that way.
fn heading_of(v: [f32; 3]) -> f32 {
    (-v[0]).atan2(v[1])
}

/// So far before someone who looks that way.
fn ahead(heading: f32, far: f32) -> [f32; 3] {
    let (sin, cos) = heading.sin_cos();
    [-sin * far, cos * far, 0.0]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + b[k])
}

fn len(a: [f32; 3]) -> f32 {
    a.iter().map(|v| v * v).sum::<f32>().sqrt()
}

/// The middle of both feet.
fn feet(g: &mut impl Game, ped: Entity) -> Option<[f32; 3]> {
    middle(g, ped, FEET)
}

fn middle(g: &mut impl Game, ped: Entity, two: [u16; 2]) -> Option<[f32; 3]> {
    let [a, b] = two.map(|t| g.bone(ped, t));
    let (a, b) = (a?, b?);
    Some(std::array::from_fn(|k| (a[k] + b[k]) * 0.5))
}

impl Feeling {
    /// Casts up to `n` lines; whether all is known.
    fn step(&mut self, g: &mut impl Game, n: usize) -> bool {
        for _ in 0..n {
            let Some(line) = self.scan.next() else { return true };
            let hit = self.cast(g, line.from, line.to);
            self.scan.take(hit);
        }
        self.scan.next().is_none()
    }

    /// Where a line first meets this object, whatever else stands on it or before it.
    fn cast(&self, g: &mut impl Game, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        let world = |p: [f32; 3]| add(self.at, turned(p.map(|v| v / 100.0), self.turn));
        let (mut a, b) = (world(from), world(to));
        for _ in 0..4 {
            let hit = g.touch(a, b)??;
            let own = turned(sub(hit.at, self.at), -self.turn).map(|v| v * 100.0);
            let inside = (0..3).all(|k| own[k] >= self.size.min[k] as f32 - 4.0 && own[k] <= self.size.max[k] as f32 + 4.0);
            if inside && (self.any || hit.entity == [0; 2] || g.model_of(hit.entity) == Some(self.model)) {
                return Some(own);
            }
            let left = sub(b, hit.at);
            let far = len(left);
            if far.is_nan() || far < 0.02 {
                return None;
            }
            a = std::array::from_fn(|k| hit.at[k] + left[k] / far * 0.01);
        }
        None
    }
}

impl Acts {
    /// At a place, or on the way back from it: the keys are for that.
    pub fn is_on(&self) -> bool {
        self.on.is_some()
    }

    /// Whether a body that does not move is on a seat or a bed of this home.
    pub fn holds(&self, pos: [f32; 3]) -> bool {
        let up = |p: &Place| pos[2] - p.at[2];
        self.all.iter().any(|p| p.does.held() != Held::Floor && p.is_by(pos) && (-0.6..1.4).contains(&up(p)))
    }

    /// Out of here, or dead: the body is the game's again at once, wherever it is.
    pub fn stop(&mut self, g: &mut impl Game) {
        self.all.clear();
        self.things.clear();
        self.vain.clear();
        (self.look_at, self.feels) = (0, None);
        let Some(on) = self.on.take() else { return };
        if !g.entity_exists(on.ped) {
            return;
        }
        if !g.is_dead(on.ped) {
            g.clear_tasks(on.ped);
        }
        on.free(g);
    }

    /// One frame in a home, on foot.
    pub fn frame(&mut self, g: &mut impl Game, a: &Around) -> Offer {
        if a.now >= self.look_at {
            self.look_at = a.now + LOOK_EVERY_MS;
            self.look(g, a.plan, a.floor);
        }
        if self.on.is_some() {
            return self.go_on(g, a);
        }
        if g.is_dead(a.ped) {
            return Offer::default();
        }
        self.feel(g, a.now, a.pos, LINES);
        let Some(mut place) = self.best(g, a) else { return Offer::default() };
        if place.does.opens() {
            let opens = a.acted.then_some((place.does, place.storey, place.item));
            return Offer { act: opens.is_none().then_some(place.does.verb()), opens, ..Offer::default() };
        }
        // At the same point, something else: water to drink at a sink.
        let also = self.all.iter().find(|p| p.at == place.at && p.does != place.does).copied();
        if a.acted {
            // Not felt yet: all of it now, rather than sit in its back.
            if self.feel_now(g, a, &place) {
                self.look(g, a.plan, a.floor);
                place = self.best(g, a).unwrap_or(place);
            }
            self.begin(g, a, place);
            return Offer::default();
        }
        if let Some(also) = also.filter(|_| a.other) {
            self.begin(g, a, also);
            return Offer::default();
        }
        Offer { act: Some(place.does.verb()), change: also.is_some(), also: also.map(|p| p.does.verb()), opens: None }
    }

    /// Something done once where one stands, looking as one looks: to eat, to drink, to cook.
    pub fn once(&mut self, g: &mut impl Game, now: u64, does: Does, moves: &'static [Move]) {
        let Some(ped) = g.player_ped().filter(|p| self.on.is_none() && !g.is_dead(*p)) else { return };
        let (Some(pos), Some(facing)) = (g.coords(ped), g.heading(ped)) else { return };
        let floor = pos[2] - BODY_M;
        let place = Place { model: 0, item: 0, does, moves, at: [pos[0], pos[1], floor], storey: 0, floor, facing, room: Room::default() };
        self.hold_to(g, now, ped, pos, place);
    }

    fn look(&mut self, g: &mut impl Game, plan: &Plan, entry: [f32; 3]) {
        self.all.clear();
        self.things.clear();
        let zero = floor_of(entry, plan);
        for (n, items) in std::iter::once(&plan.items).chain(plan.above.iter().map(|s| &s.items)).enumerate() {
            let floor = zero[2] + plan.base(n) as f32 / 100.0;
            for (at, i) in items.iter().enumerate().filter(|(_, i)| act::is_used(i.model)) {
                // Ours are as large as they say, and the game knows nothing of them.
                if !seventh_house::made::is_ours(i.model)
                    && !self.sizes.contains_key(&i.model)
                    && let Some((low, high)) = g.model_size(i.model)
                {
                    let cm = |v: f32| (v * 100.0).round() as i32;
                    self.sizes.insert(i.model, Size { min: low.map(cm), max: high.map(cm) });
                }
                let size = self.sizes.get(&i.model).copied().unwrap_or_else(|| Size::guess_of(i.model));
                let origin = [zero[0] + i.at[0] as f32 / 100.0, zero[1] + i.at[1] as f32 / 100.0, floor + i.at[2] as f32 / 100.0];
                self.things.push((i.model, origin, (i.turn as f32).to_radians()));
                let spots = match self.felt.get(&i.model) {
                    Some(f) => act::stand(i, f.spots.clone()),
                    None => act::spots(i, &size),
                };
                self.all.extend(spots.into_iter().map(|s| Place {
                    model: i.model,
                    item: at,
                    does: s.does,
                    moves: s.moves,
                    at: [zero[0] + s.at[0] as f32 / 100.0, zero[1] + s.at[1] as f32 / 100.0, floor + s.at[2] as f32 / 100.0],
                    storey: n,
                    floor,
                    // An object looks to the south when it is not turned, a ped to the north.
                    facing: wrap((s.turn as f32).to_radians() + PI),
                    room: s.room,
                }));
            }
        }
    }

    /// Feels the nearest object that was not yet, `n` lines of it.
    fn feel(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3], n: usize) {
        // Gone, or moved by who furnishes.
        self.feels = self.feels.take().filter(|f| self.things.contains(&(f.model, f.at, f.turn)));
        if self.feels.is_none() {
            let far = |t: &(u64, [f32; 3], f32)| len(sub(t.1, pos));
            let due = |t: &&(u64, [f32; 3], f32)| {
                self.sizes.contains_key(&t.0) && !self.felt.contains_key(&t.0) && far(t) < FEEL_M && self.vain.get(&t.0).is_none_or(|v| v.1 <= now)
            };
            let Some(&thing) = self.things.iter().filter(due).min_by(|a, b| far(a).total_cmp(&far(b))) else { return };
            self.feels = self.start(thing);
        }
        if self.feels.as_mut().is_some_and(|f| f.step(g, n)) {
            self.end(now);
        }
    }

    /// All of the object a place is at; false: it is known already, or never will be.
    fn feel_now(&mut self, g: &mut impl Game, a: &Around, place: &Place) -> bool {
        if !self.sizes.contains_key(&place.model) {
            self.look(g, a.plan, a.floor);
        }
        if self.felt.contains_key(&place.model) || !self.sizes.contains_key(&place.model) {
            return false;
        }
        let Some(&thing) = self.things.iter().filter(|t| t.0 == place.model).min_by(|a, b| place.far(a.1).total_cmp(&place.far(b.1))) else {
            return false;
        };
        self.feels = self.start(thing);
        if let Some(f) = &mut self.feels {
            f.step(g, usize::MAX);
            self.end(a.now);
        }
        self.felt.contains_key(&place.model)
    }

    fn start(&mut self, (model, at, turn): (u64, [f32; 3], f32)) -> Option<Feeling> {
        let size = *self.sizes.get(&model)?;
        let scan = catalogue::find(model).and_then(|o| Scan::of(o.model, size));
        if scan.is_none() {
            // Nothing to feel: as it is told.
            self.vain.insert(model, (FEELS, u64::MAX));
        }
        Some(Feeling { model, at, turn, size, scan: scan?, any: self.vain.contains_key(&model) })
    }

    fn end(&mut self, now: u64) {
        let Some(f) = self.feels.take() else { return };
        let found = f.scan.found();
        let tries = self.vain.get(&f.model).map_or(0, |v| v.0) + 1;
        if found.hits > 0 || tries >= FEELS {
            let places: Vec<_> = found.spots.iter().map(|s| (s.at, s.turn, s.room)).collect();
            tracing::info!(
                "online: home: seats of {} (try {tries}): {} of {} lines hit it, heights front to back {:?}, places {places:?}",
                catalogue::find(f.model).map_or("?", |o| o.model),
                found.hits,
                found.cast,
                found.profile,
            );
            self.felt.insert(f.model, found);
            self.look_at = 0;
        } else {
            self.vain.insert(f.model, (tries, now + AGAIN_MS));
        }
    }

    /// Whether another player is there: whoever stands before a sofa is at the nearest seat only.
    fn is_taken(&self, place: &Place, others: &[(u16, [f32; 3])]) -> bool {
        others.iter().any(|(_, o)| self.at(*o) == Some(place))
    }

    /// The place a body is at.
    fn at(&self, body: [f32; 3]) -> Option<&Place> {
        let same = |p: &&Place| p.is_by(body) && (-0.4..2.4).contains(&(body[2] - p.floor));
        self.all.iter().filter(same).min_by(|a, b| a.far(body).total_cmp(&b.far(body)))
    }

    /// The place before the player, on their storey, and theirs to take.
    fn best(&self, g: &mut impl Game, a: &Around) -> Option<Place> {
        let (sin, cos) = g.heading(a.ped)?.sin_cos();
        let feet = a.pos[2] - BODY_M;
        let how = |p: &Place| {
            let far = p.far(a.pos);
            let reach = match p.does.held() {
                Held::Seat | Held::Low => SEAT_M,
                Held::Flat => BED_M,
                Held::Floor => FLOOR_M,
            };
            let ahead = ((p.at[0] - a.pos[0]) * -sin + (p.at[1] - a.pos[1]) * cos) / far.max(0.01);
            if !(far < reach && (feet - p.floor).abs() < 0.6 && (ahead > 0.35 || far < 0.5)) {
                return None;
            }
            let zero = floor_of(a.floor, a.plan);
            let cm = |q: [f32; 3]| [0, 1].map(|k| ((q[k] - zero[k]) * 100.0).round() as i32);
            let (walls, openings) = match p.storey.checked_sub(1).map(|n| a.plan.above.get(n)) {
                None => (&a.plan.walls, &a.plan.openings),
                Some(s) => s.map(|s| (&s.walls, &s.openings))?,
            };
            (!act::walled(walls, openings, cm(a.pos), cm(p.at))).then_some(far - 0.5 * ahead)
        };
        let male = g.is_male(a.ped);
        let may = |p: &&Place| !p.moves(male).is_empty() && (p.does.opens() || !self.is_taken(p, &a.others));
        let all = self.all.iter().filter_map(|p| Some((how(p)?, p))).filter(|(_, p)| may(p));
        all.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(how, _)| a.over.is_none_or(|o| *how < o)).map(|(_, p)| *p)
    }

    fn begin(&mut self, g: &mut impl Game, a: &Around, place: Place) {
        self.hold_to(g, a.now, a.ped, a.pos, place);
    }

    fn hold_to(&mut self, g: &mut impl Game, now: u64, ped: Entity, pos: [f32; 3], place: Place) {
        let back = (pos, g.heading(ped).unwrap_or(0.0));
        g.freeze(ped, true);
        g.solid(ped, false);
        self.on = Some(On {
            ped,
            place,
            move_: 0,
            name: "",
            hash: 0,
            how: How::InPlace,
            step: Step::Starting,
            came: now,
            since: now,
            check: 0,
            back,
            root: pos,
            ahead: 0.0,
            heading: place.facing,
            turned: false,
            runs: false,
            gone: None,
            pulls: 0,
            next: now + HEAL_EVERY_MS,
            clean: false,
        });
        self.take(g, now, 0);
    }

    /// Takes the position so far down the place's list.
    fn take(&mut self, g: &mut impl Game, now: u64, n: usize) {
        let Some(on) = &mut self.on else { return };
        let moves = on.place.moves(g.is_male(on.ped));
        let Some(&(name, hash)) = moves.get(n % moves.len().max(1)) else { return };
        (on.move_, on.name, on.hash) = (n % moves.len(), name, hash);
        let from = on.place.from();
        (on.how, on.heading) = (How::all(on.place.does.held())[0], on.place.facing);
        on.root = [from[0], from[1], from[2] + BODY_M];
        on.ahead = 0.0;
        let same = self.learnt.get(&(hash, Some(on.place.kind())));
        if let Some(l) = same.or_else(|| self.learnt.get(&(hash, None))) {
            on.how = l.how;
            on.heading = wrap(on.place.facing + l.turn);
            // How far forward is the seat's own.
            on.ahead = if same.is_some() { l.ahead.min(on.most()) } else { 0.0 };
            if let Some(hips) = on.hips() {
                on.root = add(hips, turned(l.off, on.place.facing));
            }
        }
        on.start(g, now);
    }

    fn go_on(&mut self, g: &mut impl Game, a: &Around) -> Offer {
        let Some(on) = &mut self.on else { return Offer::default() };
        let now = a.now;
        if on.ped != a.ped || g.is_dead(a.ped) {
            self.stop(g);
            return Offer::default();
        }
        if let Step::Rising { from, since } = on.step {
            let part = now.saturating_sub(since) as f32 / RISES_MS as f32;
            if part >= 1.0 {
                g.set_coords_no_offset(on.ped, on.back.0);
                g.set_heading(on.ped, on.back.1);
                on.free(g);
                self.on = None;
            } else {
                // It gets up first.
                let k = (part * 2.0 - 1.0).max(0.0);
                g.hold_at(on.ped, std::array::from_fn(|i| from[i] + (on.back.0[i] - from[i]) * k));
            }
            return Offer::default();
        }
        // Two sat down at once: the one who has been in the world longer stays.
        let first = |o: &(u16, [f32; 3])| a.me.is_some_and(|me| o.0 < me) && on.place.far(o.1).min(len(sub(o.1, on.root))) < TAKEN_M * 0.6 && (o.1[2] - a.pos[2]).abs() < 0.6;
        if now.saturating_sub(on.came) < TOGETHER_MS && a.others.iter().any(first) {
            tell("Quelqu'un a pris cette place.");
            on.rise(g, now);
            return Offer::default();
        }
        if a.acted {
            on.rise(g, now);
            return Offer::default();
        }
        let moves = if on.place.once() { 1 } else { on.place.moves(g.is_male(on.ped)).len() };
        if a.other && moves > 1 {
            let next = on.move_ + 1;
            self.take(g, now, next);
        }
        let Some(on) = &mut self.on else { return Offer::default() };
        on.hold(g, a.pos);
        if now >= on.check {
            on.check = now + CHECK_MS;
            match on.step {
                Step::Starting => on.starts(g, now),
                Step::Settling { moves } => on.settle(g, moves),
                Step::There if on.place.once() => {
                    if now.saturating_sub(on.came) >= ONCE_MS {
                        on.rise(g, now);
                    }
                }
                Step::There => {
                    if on.is_over(g, now) {
                        tracing::info!("online: act: \"{}\" ended by itself", on.name);
                        on.rise(g, now);
                    } else {
                        on.creep(g);
                    }
                }
                Step::Rising { .. } => {}
            }
            if on.step == Step::There {
                on.does_good(g, now);
                let learnt = on.learnt();
                self.learnt.insert((on.hash, Some(on.place.kind())), learnt);
                self.learnt.insert((on.hash, None), learnt);
                if now.saturating_sub(on.since) >= LOG_AFTER_MS && self.logged.insert((on.name, on.place.model)) {
                    on.log(g, a.pos, self.felt.get(&on.place.model));
                }
            }
        }
        if matches!(on.step, Step::Rising { .. }) {
            return Offer::default();
        }
        Offer { act: Some(on.place.does.end()), change: moves > 1, ..Offer::default() }
    }
}

impl On {
    /// The game's again, and solid before it can fall.
    fn free(&self, g: &mut impl Game) {
        if matches!(self.place.does, Does::Wash | Does::Bath) {
            g.wet(self.ped, false);
        }
        g.solid(self.ped, true);
        g.freeze(self.ped, false);
    }

    fn start(&mut self, g: &mut impl Game, now: u64) {
        (self.step, self.since, self.check) = (Step::Starting, now, now + FIRST_CHECK_MS);
        (self.turned, self.runs, self.gone, self.pulls) = (false, false, None, 0);
        g.hold_at(self.ped, self.root);
        g.set_heading(self.ped, self.heading);
        let from = self.place.from();
        match self.how {
            How::At => g.scenario(self.ped, self.hash, Some((from, self.heading)), true),
            How::Enter => g.scenario(self.ped, self.hash, None, true),
            How::InPlace => g.scenario(self.ped, self.hash, None, false),
            How::Clip => self.runs = g.play_clip(self.ped, LAST_DICT, LAST_CLIP),
        }
    }

    /// Up, and back to where they stood.
    fn rise(&mut self, g: &mut impl Game, now: u64) {
        g.end_scenario(self.ped);
        self.step = Step::Rising { from: self.root, since: now };
    }

    /// Where the hips go; `None`: the feet are on the floor.
    fn hips(&self) -> Option<[f32; 3]> {
        self.place.hips().map(|h| add(h, ahead(self.place.facing, self.ahead)))
    }

    /// How far forward the body may be moved: the thighs stay on the seat.
    fn most(&self) -> f32 {
        let front = self.place.room.front as f32 / 100.0;
        match self.place.does.held() {
            Held::Seat if front > 0.0 => (front - THIGHS_M).clamp(0.0, AHEAD_M),
            Held::Seat | Held::Flat => AHEAD_M / 2.0,
            // Its back is against the end of the bath as it is.
            Held::Low | Held::Floor => 0.0,
        }
    }

    /// How far forward it has to be moved still, for nothing of it to be in the seat's back or
    /// under the seat.
    fn sunk(&self, g: &mut impl Game) -> f32 {
        let (room, mut need) = (self.place.room, 0.0f32);
        let m = |cm: i32| cm as f32 / 100.0;
        let flat = self.place.does.held() == Held::Flat;
        if let Some([hips, shoulders]) = room.back {
            for (tag, flesh) in FLESH_M.into_iter().filter(|f| !flat || f.0 == HEAD) {
                let Some([far, up]) = g.bone(self.ped, tag).map(|b| self.place.seen(b)) else { continue };
                // What is well over the back can lean on nothing.
                if up < m(room.top) + 0.05 {
                    // The back leans: felt at 20 and at 48 over the seat, about.
                    let face = m(hips) + m(shoulders - hips) * ((up - 0.20) / 0.28).clamp(0.0, 1.0);
                    need = need.max(flesh - face - far);
                }
            }
        }
        if let Some(base) = room.base.filter(|_| !flat) {
            for tag in FEET {
                let Some([far, up]) = g.bone(self.ped, tag).map(|b| self.place.seen(b)) else { continue };
                // Not the ones that are up on the seat.
                if up < -0.12 {
                    need = need.max(m(base) + HEEL_M - far);
                }
            }
        }
        need.min(self.most() - self.ahead).max(0.0)
    }

    /// Someone who leans back later on, or moves their feet, goes forward a little at a time.
    fn creep(&mut self, g: &mut impl Game) {
        let need = self.sunk(g);
        if need > 2.0 * SUNK_M {
            let by = need.min(CREEP_M);
            self.ahead += by;
            self.root = add(self.root, ahead(self.place.facing, by));
            g.hold_at(self.ped, self.root);
        }
    }

    /// Where it is put, whatever the animation does with it.
    fn hold(&mut self, g: &mut impl Game, pos: [f32; 3]) {
        if len(sub(pos, self.root)) > DRIFT_M {
            self.pulls += 1;
            g.hold_at(self.ped, self.root);
        }
        if g.heading(self.ped).is_some_and(|h| wrap(h - self.heading).abs() > 0.03) {
            g.set_heading(self.ped, self.heading);
        }
    }

    /// Whether the body is as someone who sits, or lies; `None`: its bones are not known.
    fn fits(&self, g: &mut impl Game) -> Option<bool> {
        let hips = g.bone(self.ped, HIPS)?;
        match self.place.does.held() {
            Held::Seat | Held::Low => feet(g, self.ped).map(|f| hips[2] - f[2] < STANDS_M),
            Held::Flat => g.bone(self.ped, HEAD).map(|h| (h[2] - hips[2]).abs() < UPRIGHT_M),
            Held::Floor => None,
        }
    }

    fn starts(&mut self, g: &mut impl Game, now: u64) {
        if self.how == How::Clip {
            self.runs = self.runs || g.play_clip(self.ped, LAST_DICT, LAST_CLIP);
        } else {
            self.runs = g.in_scenario(self.ped, self.hash);
        }
        let fits = self.fits(g);
        // The bones are right even when the game does not say what it plays.
        if fits == Some(true) || self.runs && fits.is_none() {
            self.step = if self.place.hips().is_some() && fits.is_some() { Step::Settling { moves: 0 } } else { Step::There };
            return;
        }
        if now.saturating_sub(self.since) < if self.runs { SITS_MS } else { STARTS_MS } {
            return;
        }
        let ways = How::all(self.place.does.held());
        let next = ways.iter().position(|w| *w == self.how).and_then(|i| ways.get(i + 1));
        tracing::warn!(
            "online: act: \"{}\" ({:08X}) by {:?}: {}{}",
            self.name,
            self.hash,
            self.how,
            if self.runs { "it runs, but the body does not sit or lie" } else { "it does not start" },
            if next.is_some() { ": another way" } else { ": given up" }
        );
        match next {
            Some(&how) => {
                self.how = how;
                self.start(g, now);
            }
            None if self.place.once() => self.step = Step::There,
            None => {
                tell("L'animation ne démarre pas ici.");
                self.rise(g, now);
            }
        }
    }

    /// Moves the body until its hips are on the seat, its legs, or its feet, are the right way, and
    /// nothing of it is in the back.
    fn settle(&mut self, g: &mut impl Game, moves: u8) {
        self.step = if moves >= MOVES { Step::There } else { Step::Settling { moves: moves + 1 } };
        let (Some(want), Some(hips)) = (self.hips(), g.bone(self.ped, HIPS)) else {
            self.step = Step::There;
            return;
        };
        if !std::mem::replace(&mut self.turned, true) {
            let way = match self.place.does.held() {
                Held::Flat => g.bone(self.ped, HEAD).map(|h| sub(hips, h)),
                _ => feet(g, self.ped).map(|f| sub(f, hips)),
            };
            if let Some(way) = way.filter(|w| w[0].hypot(w[1]) > 0.15) {
                let off = wrap(self.place.facing - heading_of(way));
                let quarters = (off / FRAC_PI_2).round();
                if quarters != 0.0 {
                    self.heading = wrap(self.heading + quarters * FRAC_PI_2);
                    g.set_heading(self.ped, self.heading);
                    // Seen from there first.
                    return;
                }
            }
        }
        let off = sub(want, hips);
        if len(off) < FITS_M {
            // Not while it is still sitting down.
            if moves >= MOVES / 2 {
                let need = self.sunk(g);
                if need > SUNK_M {
                    self.ahead += need;
                    self.step = Step::Settling { moves: MOVES / 2 };
                } else {
                    self.step = Step::There;
                }
            }
            return;
        }
        let root: [f32; 3] = std::array::from_fn(|k| self.root[k] + off[k] * 0.8);
        // Further than a body is long, it is not a body that sits there.
        if len(sub(root, self.place.at)) < 2.2 {
            self.root = root;
            g.hold_at(self.ped, root);
        } else {
            self.step = Step::There;
        }
    }

    fn learnt(&self) -> Learnt {
        let off = self.hips().map_or([0.0; 3], |hips| turned(sub(self.root, hips), -self.place.facing));
        Learnt { how: self.how, off, turn: wrap(self.heading - self.place.facing), ahead: self.ahead }
    }

    /// The game stopped it: a blow, or a task of another part.
    fn is_over(&mut self, g: &mut impl Game, now: u64) -> bool {
        if !self.runs || self.how == How::Clip || g.in_scenario(self.ped, self.hash) {
            self.gone = None;
            return false;
        }
        now.saturating_sub(*self.gone.get_or_insert(now)) >= STARTS_MS
    }

    /// Sleeping gives strength back, and so does water; a shower and a bath wash. What is eaten
    /// out of a fridge is [`super::fridge`]'s.
    fn does_good(&mut self, g: &mut impl Game, now: u64) {
        match self.place.does {
            Does::Sleep if now >= self.next => {
                self.next = now + HEAL_EVERY_MS;
                g.heal(self.ped, HEAL);
            }
            Does::Drink if self.place.model != 0 && !self.clean => {
                self.clean = true;
                g.heal(self.ped, WATER);
            }
            Does::Wash | Does::Bath => {
                if now >= self.next || self.next > now + WET_EVERY_MS {
                    self.next = now + WET_EVERY_MS;
                    g.wet(self.ped, true);
                }
                if !self.clean && now.saturating_sub(self.came) >= CLEAN_MS {
                    self.clean = true;
                    g.wash(self.ped);
                }
            }
            _ => {}
        }
    }

    fn log(&self, g: &mut impl Game, pos: [f32; 3], felt: Option<&Found>) {
        let model = catalogue::find(self.place.model).map_or("?", |o| o.model);
        let deg = |h: f32| h.to_degrees().round();
        let (from, runs) = (self.place.from(), g.in_scenario(self.ped, self.hash));
        // Of each part, centimetres before the seat's middle, and over the seat.
        let p = &self.place;
        let cm = |b: Option<[f32; 3]>| b.map(|b| p.seen(b).map(|v| (v * 100.0).round() as i32));
        let [hips, chest, neck, head] = [HIPS, CHEST, NECK, HEAD].map(|t| cm(g.bone(self.ped, t)));
        let (knees, feet) = (cm(middle(g, self.ped, KNEES)), cm(feet(g, self.ped)));
        let room = &p.room;
        let seat = match room.known {
            Known::Guessed => "guessed",
            Known::Height => "its height felt",
            Known::Measured => "felt",
            Known::Stated => "told",
        };
        let (cast, hits, profile) = felt.map_or((0, 0, &[][..]), |f| (f.cast, f.hits, &f.profile[..]));
        tracing::info!(
            "online: act: {model}: {:?} \"{}\" ({:08X}) by {:?}: seat {seat} ({hits} of {cast} lines hit it): {} cm over the floor, back {:?} behind, {} high, front {} ahead, base {:?}, heights front to back {profile:?}; asked {from:.2?} heading {}; after {} ms, cm ahead and up of the seat: hips {hips:?} chest {chest:?} neck {neck:?} head {head:?} knees {knees:?} feet {feet:?}, moved {} ahead of {} at most; the body is at {pos:.2?} heading {}, runs: {runs}, put back {} times, middle from hips {:.2?}",
            self.place.does,
            self.name,
            self.hash,
            self.how,
            ((p.at[2] - p.floor) * 100.0).round(),
            room.back,
            room.top,
            room.front,
            room.base,
            deg(self.place.facing),
            LOG_AFTER_MS,
            (self.ahead * 100.0).round(),
            (self.most() * 100.0).round(),
            deg(self.heading),
            self.pulls,
            self.learnt().off,
        );
    }
}
