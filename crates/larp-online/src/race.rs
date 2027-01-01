//! A race, in the game of who races (`seventh_house::race`; the rules are the server's,
//! `online/server/src/core/race.rs`). What the server says is [`Play`] and [`Now`]; from them the
//! player's car is made on the grid and held until the moment all games share, the next gate is
//! shown in the world, on the map and by the way there, and a key held puts the car back at the
//! last gate. The gates one goes through count here at once, and are the server's a moment later.
//!
//! The checkpoint is the story's own; the numbers are [`crate::race_paint`]'s. How the story shows
//! a race is known from FasterMP (GPL-3.0-or-later, `mods/sixm/src/race.rs` and
//! `apps/sixm-server/resources/race`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use seventh_house::race::{BACK, Back, GHOST_MS, HOLD_MS, NOW, Now, Phase, Play, RACE};
use seventh_proto::phone::{Call, Says};
use seventh_proto::tdiff;

use crate::atlas::{Kind, Sign};
use crate::cars::Cars;
use crate::engine::PedTask;
use crate::natives::{Entity, Game};
use crate::net::{Outgoing, Shared};

/// The numbers of what the game asks: this many after [`RACE`].
pub(crate) const ASKS: u32 = 0x1_0000;
/// The middle of a car over the ground, as it is made and put there.
const OVER_GROUND_M: f32 = 0.7;
/// A car just made takes its colours after this, and the player after this.
const PAINT_MS: u64 = 1_500;
const NEW_MS: u64 = 1_800;
/// Not made by then: once more.
const MAKES_MS: u64 = 8_000;
const AGAIN_MS: u64 = 1_000;
/// Out of the car for so long, one is in it again: thrown off a bike, one falls first.
const OUT_MS: u64 = 1_200;
/// A gate the server does not know of after this was none.
const SAYS_MS: u64 = 1_500;
/// Two places further apart than this were no way driven.
const JUMP_M: f32 = 20.0;
/// Slower than this for so long, on its roof or on its wheels, the key is offered.
const STANDS_MPS: f32 = 1.5;
const STANDS_MS: u64 = 4_000;
const LIES_MS: u64 = 1_200;
/// Cars that go through each other hit again once they are this far apart.
const CLEAR_M: f32 = 6.0;
/// That they do is said again this often.
const THROUGH_MS: u64 = 500;
/// What one sees of a car one goes through, of 255.
const GHOST: u8 = 150;
/// A car nobody is in any more goes after this all the same.
const LEFT_MS: u64 = 1_500;
/// Who is in rolls out: what is left of their speed after a second.
const ROLLS_OUT: f32 = 0.35;

/// What the server said of the race the player is in.
#[derive(Clone, Debug)]
pub struct Told {
    pub play: Arc<Play>,
    pub now: Option<Now>,
    /// When [`Told::now`] came.
    pub at: u64,
    /// Where the player is put back, and by which answer.
    pub back: Option<(u32, [f32; 4])>,
}

/// What the server says by itself, or answers, about a race; false: it is about something else.
pub(crate) fn hear(race: &mut Option<Told>, says: &Says, now: u64) -> bool {
    match says.number {
        RACE => {
            let play = serde_json::from_str::<Option<Play>>(&says.body).ok().flatten();
            *race = play.map(|p| match race.take() {
                Some(t) => Told { play: Arc::new(p), ..t },
                None => Told { play: Arc::new(p), now: None, at: now, back: None },
            });
        }
        NOW => {
            if let (Some(t), Ok(n)) = (race, serde_json::from_str(&says.body)) {
                (t.now, t.at) = (Some(n), now);
            }
        }
        n if (RACE..=RACE + ASKS).contains(&n) => {
            if let (Some(t), true, Ok(b)) = (race, says.ok, serde_json::from_str::<Back>(&says.body)) {
                t.back = Some((n, b.at));
            }
        }
        _ => return false,
    }
    true
}

/// The race the player is in, if any.
pub(crate) fn on(net: &Shared) -> Option<&Told> {
    net.race.as_ref().filter(|_| net.state.is_welcomed() && net.playing.is_some())
}

impl Told {
    fn phase(&self) -> Phase {
        self.now.as_ref().map_or(Phase::Ready, |n| n.phase)
    }

    /// Since it began, in milliseconds on the clock all games share; before, less than nothing.
    pub(crate) fn since(&self, server_now: Option<u32>) -> Option<i32> {
        Some(tdiff(server_now?, self.now.as_ref()?.go?))
    }

    /// The player's own time, once they are in.
    pub(crate) fn mine(&self) -> Option<u32> {
        self.now.as_ref()?.rows.iter().find(|r| r.n == self.play.me)?.ms
    }
}

/// What the tick, the keys and the picture share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hand {
    /// One may be put back; and there is a reason to.
    on: bool,
    pub(crate) stuck: bool,
    pub(crate) key: u8,
    pub(crate) since: Option<u64>,
    held: bool,
    took: bool,
    /// Gates the player went through, as they see it, and where they are.
    pub(crate) passed: u32,
    pub(crate) at: Option<[f32; 3]>,
    /// The game shows the next gate itself.
    pub(crate) shown: bool,
}

impl Hand {
    const fn new() -> Hand {
        Hand { on: false, stuck: false, key: b'E', since: None, held: true, took: false, passed: 0, at: None, shown: false }
    }

    /// One look at the key; whether it is ours now.
    pub(crate) fn act(&mut self, held: bool, key: u8, may: bool, now: u64) -> bool {
        let pressed = !std::mem::replace(&mut self.held, held) && held;
        self.key = key;
        if !self.on || !may || !held {
            self.since = None;
            return self.on && may && self.stuck;
        }
        if pressed {
            self.since = Some(now);
        }
        // Once for one press.
        if self.since.is_some_and(|at| now.saturating_sub(at) >= HOLD_MS) {
            (self.took, self.since) = (true, None);
        }
        true
    }

    pub(crate) fn part(&self, now: u64) -> f32 {
        self.since.map_or(0.0, |at| (now.saturating_sub(at) as f32 / HOLD_MS as f32).min(1.0))
    }
}

#[cfg(not(test))]
pub(crate) fn hand() -> MutexGuard<'static, Hand> {
    static HAND: Mutex<Hand> = Mutex::new(Hand::new());
    HAND.lock().unwrap_or_else(|e| e.into_inner())
}

/// Each test has its own.
#[cfg(test)]
pub(crate) fn hand() -> MutexGuard<'static, Hand> {
    thread_local!(static HAND: &'static Mutex<Hand> = Box::leak(Box::new(Mutex::new(Hand::new()))));
    HAND.with(|h| *h).lock().unwrap_or_else(|e| e.into_inner())
}

/// The car one races.
#[derive(Clone, Copy, Debug, Default)]
enum Car {
    #[default]
    None,
    Waits { until: u64 },
    Comes { ticket: u32, since: u64 },
    Here { car: Entity, since: u64, painted: bool, sat: bool },
}

/// Another racer's car, as it was last seen.
#[derive(Clone, Copy, Debug)]
struct Other {
    car: Entity,
    at: [f32; 3],
    /// Put back somewhere: nobody hits it until then.
    ghost: u64,
    through: bool,
    said: u64,
}

#[derive(Debug, Default)]
pub struct Race {
    is_on: bool,
    count: u32,
    asked: u32,
    car: Car,
    frozen: bool,
    /// They died: the next car is made at the last gate.
    lost: bool,
    out_since: Option<u64>,
    passed: u32,
    /// The server does not know of the last gate yet.
    ahead: Option<u64>,
    last: Option<[f32; 3]>,
    slow: Option<u64>,
    ghost: u64,
    others: BTreeMap<u16, Other>,
    /// The gate shown, and the game's own checkpoint for it.
    gate: Option<(u32, Option<i32>)>,
    /// The player's own point on the map, as it was.
    way: Option<[f32; 2]>,
    stepped: u64,
    /// Cars of races that are over.
    old: Vec<(Entity, u64)>,
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

/// The next gate and the line, as the map shows them.
fn signs(p: &Play, passed: u32) -> Vec<Sign> {
    let Some(next) = p.next(passed) else { return Vec::new() };
    let last = passed + 1 == p.whole();
    let n = passed as usize % p.gates.len() + 1;
    let mut all = vec![(Kind::Races, next.at, if last { "Arrivée".into() } else { format!("Passage {n}") })];
    let line = p.gates[p.gates.len() - 1].at;
    if n != p.gates.len() {
        all.push((Kind::Exit, line, if p.closed { "Ligne".into() } else { "Arrivée".into() }));
    }
    all
}

impl Race {
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    /// The player's own car.
    pub(crate) fn car(&self) -> Option<Entity> {
        match self.car {
            Car::Here { car, .. } => Some(car),
            _ => None,
        }
    }

    /// The world is loaded anew: nothing of it is there any more.
    pub fn world_gone(&mut self) {
        (self.car, self.frozen, self.gate, self.last) = (Car::None, false, None, None);
        self.others.clear();
        self.old.clear();
    }

    /// Each frame, wherever the player is. True on the frame a race begins.
    pub fn hold(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>, free: bool, net: &Shared) -> bool {
        let told = on(net);
        let began = told.is_some() && !self.is_on;
        if began {
            self.is_on = true;
            *hand() = Hand::new();
            self.way = g.waypoint();
            if let Some(t) = told {
                tracing::info!("online: race: {} laps of {}, {} racers, {}", t.play.laps, t.play.track, t.play.racers.len(), if t.play.solid { "cars hit each other" } else { "through each other" });
            }
        } else if told.is_none() && self.is_on {
            tracing::info!("online: race: over, {} gates passed", self.passed);
            self.ends(g, now, ped);
        }
        if free {
            self.old.retain(|&(car, since)| {
                let inside = ped.is_some_and(|p| g.vehicle_of(p) == Some(car));
                let waits = g.entity_exists(car) && inside && now.saturating_sub(since) < LEFT_MS;
                if !waits && g.entity_exists(car) {
                    g.hide_vehicle(car, true);
                    g.delete_vehicle(car);
                }
                waits
            });
        }
        began
    }

    fn ends(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>) {
        self.drop_car(g, now, ped);
        for o in self.others.values().filter(|o| o.through) {
            if g.entity_exists(o.car) {
                g.fade_object(o.car, 255);
            }
        }
        if let Some((_, Some(marker))) = self.gate {
            g.remove_checkpoint(marker);
        }
        match self.way {
            Some(at) => g.set_waypoint(at),
            None => g.clear_waypoint(),
        }
        crate::atlas::set_heist(Vec::new());
        *hand() = Hand::new();
        *self = Race { count: self.count, old: std::mem::take(&mut self.old), ..Race::default() };
    }

    fn drop_car(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>) {
        if let Some(car) = self.car().filter(|c| g.entity_exists(*c)) {
            g.freeze(car, false);
            g.only_driver(car, None);
            if let Some(ped) = ped.filter(|p| g.vehicle_of(*p) == Some(car)) {
                g.leave(ped, car, crate::homes::garage::AT_ONCE);
            }
            self.old.push((car, now));
        }
        (self.car, self.frozen, self.out_since) = (Car::None, false, None);
    }

    /// Each frame in the world, while a race is on.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, dead: bool, net: &Shared, cars: &Cars, out: &mut Vec<Outgoing>) {
        let Some(told) = on(net) else { return };
        let play = &*told.play;
        let dt = now.saturating_sub(std::mem::replace(&mut self.stepped, now)).min(100) as f32 / 1_000.0;
        let known = told.now.as_ref().map_or(0, |n| n.passed);
        let since = told.since(net.server_now(now));
        // Nobody goes before the moment all games share, whatever this one was told when.
        let goes = matches!(told.phase(), Phase::Count | Phase::On) && since.is_some_and(|ms| ms >= 0);
        let is_in = told.mine().is_some() || self.passed >= play.whole();
        if known >= self.passed {
            (self.passed, self.ahead) = (known, None);
        } else if self.ahead.is_none_or(|at| now.saturating_sub(at) >= SAYS_MS) {
            tracing::info!("online: race: the server knows of {known} gates, not {}", self.passed);
            (self.passed, self.ahead) = (known, None);
        }
        if dead {
            (self.lost, self.last) = (true, None);
        } else {
            if std::mem::take(&mut self.lost) {
                self.drop_car(g, now, Some(ped));
            }
            let spot = if since.is_some_and(|ms| ms >= 0) { play.back(known) } else { play.grid };
            self.drive(g, now, ped, play, spot, goes);
        }
        let at = self.car().filter(|_| !dead).and_then(|c| g.coords(c));
        if let (Some(car), true, false) = (self.car(), goes, dead) {
            self.pass(g, now, car, play, at);
        }
        g.keep_aboard();
        if let (Some(car), true, false) = (self.car(), is_in || told.phase() == Phase::Over, dead) {
            g.keep_still();
            let v = g.velocity(car).unwrap_or_default();
            let left = ROLLS_OUT.powf(dt);
            g.set_velocity(car, [v[0] * left, v[1] * left, v[2]]);
        }
        self.through(g, now, play, net, cars);
        self.show(g, play);

        let may = goes && !dead && !is_in && self.car().is_some();
        let took = {
            let mut h = hand();
            (h.on, h.stuck) = (may, may && self.is_stuck(now));
            (h.passed, h.at) = (self.passed, at);
            h.shown = self.gate.is_some_and(|g| g.1.is_some());
            std::mem::take(&mut h.took) && may
        };
        if took {
            self.count = (self.count + 1) % ASKS;
            self.asked = RACE + 1 + self.count;
            out.push(Outgoing::Call(Call { number: self.asked, route: BACK.into(), body: "null".into() }));
        }
        if let (Some((n, to)), Some(car)) = (told.back, self.car())
            && n == self.asked
        {
            self.asked = 0;
            g.repair(car);
            self.put(g, car, to);
            g.engine_on(car);
            (self.ghost, self.last, self.slow) = (now + GHOST_MS, None, None);
        }
    }

    fn put(&mut self, g: &mut impl Game, car: Entity, to: [f32; 4]) {
        let z = g.ground([to[0], to[1], to[2] + 2.0]).filter(|z| (z - to[2]).abs() < 2.0).unwrap_or(to[2]);
        g.set_coords_no_offset(car, [to[0], to[1], z + OVER_GROUND_M]);
        g.set_heading(car, to[3]);
        g.set_velocity(car, [0.0; 3]);
        g.upright(car);
    }

    /// The car is made, the player in it, and both are held until it begins.
    fn drive(&mut self, g: &mut impl Game, now: u64, ped: Entity, play: &Play, spot: [f32; 4], goes: bool) {
        let Some(ride) = &play.car else { return };
        self.car = match self.car {
            Car::Waits { until } if now < until => self.car,
            Car::None | Car::Waits { .. } => match g.request_model(ride.model).then(|| g.start_vehicle(ride.model, [spot[0], spot[1], spot[2] + OVER_GROUND_M], spot[3])) {
                Some(Some(ticket)) => Car::Comes { ticket, since: now },
                Some(None) => Car::Waits { until: now + AGAIN_MS },
                None => Car::None,
            },
            Car::Comes { ticket, since } => match g.poll_ped(ticket) {
                PedTask::Done(car) => {
                    g.keep_vehicle(car, false);
                    g.freeze(car, true);
                    self.frozen = true;
                    Car::Here { car, since: now, painted: ride.look.is_none(), sat: false }
                }
                PedTask::Waiting if now.saturating_sub(since) < MAKES_MS => self.car,
                _ => {
                    tracing::warn!("online: race: vehicle {:#018x} was not made, once more", ride.model);
                    Car::Waits { until: now + AGAIN_MS }
                }
            },
            Car::Here { car, .. } if !g.entity_exists(car) => {
                tracing::warn!("online: race: the car is gone, another is made");
                Car::None
            }
            Car::Here { car, since, mut painted, sat } => {
                let age = now.saturating_sub(since);
                if !painted && age >= PAINT_MS {
                    painted = true;
                    ride.look.map(|look| g.apply_preset(car, look));
                }
                let mut sits = sat;
                if !sat && (ride.look.is_none() || age >= NEW_MS) {
                    sits = true;
                    g.put_in_seat(ped, car, crate::cars::DRIVER.into());
                    g.engine_on(car);
                    g.only_driver(car, Some(ped));
                } else if sat {
                    if g.vehicle_of(ped) == Some(car) {
                        self.out_since = None;
                    } else if now.saturating_sub(*self.out_since.get_or_insert(now)) >= OUT_MS {
                        self.out_since = None;
                        g.put_in_seat(ped, car, crate::cars::DRIVER.into());
                        g.engine_on(car);
                    }
                }
                if self.frozen && sits && goes {
                    self.frozen = false;
                    g.freeze(car, false);
                    g.engine_on(car);
                }
                Car::Here { car, since, painted, sat: sits }
            }
        };
    }

    /// The gates the car went through since the last frame, and whether it gets anywhere.
    fn pass(&mut self, g: &mut impl Game, now: u64, car: Entity, play: &Play, at: Option<[f32; 3]>) {
        let Some(at) = at else { return };
        if let Some(from) = self.last.replace(at).filter(|from| far(*from, at) <= JUMP_M) {
            let mut behind = 0.0;
            while let Some(part) = play.next(self.passed).and_then(|n| n.crossed(from, at)).filter(|p| *p >= behind) {
                (behind, self.passed, self.ahead) = (part, self.passed + 1, Some(now));
            }
        }
        let v = g.velocity(car).unwrap_or_default();
        if v[0].hypot(v[1]) >= STANDS_MPS {
            self.slow = None;
        } else {
            let since = *self.slow.get_or_insert(now);
            if !g.on_wheels(car) {
                // Offered sooner.
                self.slow = Some(since.min(now.saturating_sub(STANDS_MS - LIES_MS)));
            }
        }
    }

    fn is_stuck(&self, now: u64) -> bool {
        self.slow.is_some_and(|at| now.saturating_sub(at) >= STANDS_MS)
    }

    /// Whom the player's car goes through: everyone, or whoever was just put back, until they are
    /// out of each other.
    fn through(&mut self, g: &mut impl Game, now: u64, play: &Play, net: &Shared, cars: &Cars) {
        let Some(mine) = self.car() else { return };
        let Some(me) = g.coords(mine) else { return };
        for r in play.racers.iter().filter(|r| Some(r.net) != net.my_id) {
            let seat = net.remotes.get(&r.net).and_then(|r| r.seat);
            let Some((car, at)) = seat.and_then(|s| cars.handle(s.0)).filter(|c| *c != mine).and_then(|c| Some((c, g.coords(c)?))) else { continue };
            let was = self.others.get(&r.net).copied().filter(|o| o.car == car);
            let mut o = was.unwrap_or(Other { car, at, ghost: 0, through: false, said: 0 });
            if far(o.at, at) > JUMP_M {
                o.ghost = now + GHOST_MS;
            }
            o.at = at;
            let apart = far(me, at);
            let through = !play.solid || now < self.ghost || now < o.ghost || o.through && apart < CLEAR_M;
            if through && (!o.through || now.saturating_sub(o.said) >= THROUGH_MS) {
                g.pass_through(mine, car, true);
                o.said = now;
            }
            if through != o.through {
                if !through {
                    g.pass_through(mine, car, false);
                }
                g.fade_object(car, if through { GHOST } else { 255 });
                o.through = through;
            }
            self.others.insert(r.net, o);
        }
    }

    /// The next gate: in the world, on the map, and the way there.
    fn show(&mut self, g: &mut impl Game, play: &Play) {
        if self.gate.is_some_and(|s| s.0 == self.passed) {
            return;
        }
        if let Some((_, Some(old))) = self.gate {
            g.remove_checkpoint(old);
        }
        let next = play.next(self.passed);
        let marker = next.and_then(|n| g.checkpoint(n.at, self.passed + 1 == play.whole()));
        if let Some(n) = next {
            g.set_waypoint([n.at[0], n.at[1]]);
        } else {
            g.clear_waypoint();
        }
        crate::atlas::set_heist(signs(play, self.passed));
        self.gate = Some((self.passed, marker));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::ConnState;
    use crate::remotes::fake::FakeGame;
    use seventh_house::race::{Racer, Ride, Row, track};

    const MODEL: u64 = 0xCA;

    pub(crate) fn play(solid: bool) -> Play {
        let t = track();
        Play {
            trial: false,
            track: t.name.clone(),
            class: "Sportives".into(),
            gates: t.lap(),
            closed: true,
            laps: 2,
            solid,
            prize: 10_000,
            racers: vec![Racer { net: 7, name: "Ana".into() }, Racer { net: 3, name: "Marcus".into() }],
            me: 0,
            grid: t.place(0),
            car: Some(Ride { model: MODEL, name: "Furia".into(), look: None }),
            record: None,
            mine: None,
        }
    }

    pub(crate) fn now_is(phase: Phase, go: Option<u32>, passed: u32) -> Now {
        let row = |n, passed| Row { n, passed, ms: None, out: false };
        Now { phase, go, left: None, passed, laps: vec![], rows: vec![row(0, passed), row(1, 0)], result: None }
    }

    /// The clock of the game is the server's.
    pub(crate) fn told(p: Play, n: Now) -> Shared {
        let mut net = Shared::new("me");
        (net.state, net.my_id, net.offset) = (ConnState::Welcomed { id: 7 }, Some(7), Some(0));
        let look = seventh_proto::Look::default();
        net.playing = Some(seventh_proto::roster::Entry { id: 4, name: "Ana".into(), look, money: 0, xp: 0, manner: Default::default() });
        net.race = Some(Told { play: Arc::new(p), now: Some(n), at: 0, back: None });
        net
    }

    struct Trial {
        g: FakeGame,
        r: Race,
        net: Shared,
        now: u64,
        out: Vec<Outgoing>,
        cars: Cars,
    }

    impl Trial {
        fn new(p: Play, n: Now) -> Trial {
            let mut g = FakeGame::in_world();
            g.loaded_models.insert(MODEL);
            Trial { g, r: Race::default(), net: told(p, n), now: 10_000, out: vec![], cars: Cars::default() }
        }

        fn frame(&mut self) {
            self.now += 16;
            let (me, dead) = (self.g.player.unwrap(), self.g.dead);
            self.r.hold(&mut self.g, self.now, Some(me), true, &self.net);
            self.r.step(&mut self.g, self.now, me, dead, &self.net, &self.cars, &mut self.out);
        }

        fn frames(&mut self, n: usize) {
            (0..n).for_each(|_| self.frame());
        }

        fn says(&mut self, n: Now) {
            self.net.race.as_mut().unwrap().now = Some(n);
        }

        fn car(&self) -> Entity {
            self.r.car().unwrap()
        }

        /// The car is there on the next frame.
        fn at(&mut self, at: [f32; 3]) {
            let car = self.car();
            self.g.coords.insert(car, at);
            self.g.velocities.insert(car, [0.0, 50.0, 0.0]);
            self.frame();
        }
    }

    #[test]
    fn the_car_waits_on_the_grid_for_the_moment_all_games_share() {
        let mut t = Trial::new(play(false), now_is(Phase::Ready, None, 0));
        t.frames(20);
        let (me, car, grid) = (t.g.player.unwrap(), t.car(), play(false).grid);
        assert_eq!(t.g.seated.get(&me), Some(&(car, -1)));
        assert!(t.g.frozen.contains(&car) && t.g.only.get(&car) == Some(&me) && t.g.kept_aboard > 10);
        assert!(far(t.g.coords[&car], [grid[0], grid[1], grid[2]]) < 1.0);
        // Known, and not come yet; then it goes by this game's own look at the clock.
        let go = t.now as u32 + 320;
        t.says(now_is(Phase::Count, Some(go), 0));
        t.frames(18);
        assert!(t.g.frozen.contains(&car), "no false start");
        t.frames(3);
        assert!(!t.g.frozen.contains(&car));
        // Over: back as it was, the car taken away.
        t.net.race = None;
        t.g.seated.clear();
        t.frames(2);
        assert!(!t.r.is_on() && t.g.deleted.contains(&car) && t.g.checkpoints.is_empty() && t.g.waypoint.is_none());
    }

    #[test]
    fn the_next_gate_is_shown_at_once_and_the_server_has_the_last_word() {
        let mut t = Trial::new(play(false), now_is(Phase::On, Some(5_000), 0));
        t.g.waypoint = Some([9.0, 9.0]);
        t.frames(20);
        let all = play(false).gates;
        let shown = |t: &Trial| t.g.checkpoints.values().copied().collect::<Vec<_>>();
        assert_eq!((shown(&t), t.g.waypoint), (vec![(all[0].at, false)], Some([all[0].at[0], all[0].at[1]])));
        t.at([0.0, 375.0, 5.0]);
        t.at([0.0, 383.0, 5.0]);
        assert_eq!((shown(&t), hand().passed), (vec![(all[1].at, false)], 1), "at once");
        t.says(now_is(Phase::On, Some(5_000), 1));
        t.frames(200);
        assert_eq!(hand().passed, 1);
        // Through the next, which the server never hears of: taken back.
        t.at([100.0, 385.0, 5.0]);
        t.at([100.0, 384.0, 5.0]);
        t.at([100.0, 376.0, 5.0]);
        assert_eq!(hand().passed, 2);
        t.frames(100);
        assert_eq!(hand().passed, 1);
        // The last of all has the flag.
        t.says(now_is(Phase::On, Some(5_000), 9));
        t.frame();
        assert_eq!(shown(&t), [(all[4].at, true)]);
        // And the player's own point on the map is theirs again.
        t.net.race = None;
        t.frame();
        assert_eq!(t.g.waypoint, Some([9.0, 9.0]));
    }

    #[test]
    fn the_key_held_puts_one_back_at_the_last_gate_once() {
        let mut t = Trial::new(play(true), now_is(Phase::On, Some(5_000), 1));
        t.frames(20);
        let car = t.car();
        assert!(!hand().stuck);
        t.frames(260);
        assert!(hand().stuck && hand().act(false, b'E', true, t.now), "it stands: the key is offered");
        for i in 0..200 {
            hand().act(true, b'E', true, t.now + i * 10);
            t.frame();
        }
        let asks: Vec<u32> = t.out.iter().filter_map(|o| if let Outgoing::Call(c) = o { (c.route == BACK).then_some(c.number) } else { None }).collect();
        assert!(asks.len() == 1 && asks[0] > RACE && asks[0] <= RACE + ASKS, "{asks:?}");
        let mut race = t.net.race.take();
        let body = serde_json::to_string(&Back { at: [0.0, 380.0, 5.0, 1.0] }).unwrap();
        assert!(hear(&mut race, &Says { number: asks[0], ok: true, body }, t.now) && !hear(&mut race, &Says { number: 4, ok: true, body: "null".into() }, t.now));
        t.net.race = race;
        t.frames(3);
        assert!(far(t.g.coords[&car], [0.0, 380.0, 5.7]) < 0.1 && t.g.headings[&car] == 1.0 && t.g.velocities[&car] == [0.0; 3]);
        // Done once: driven on, it is not put back again.
        t.at([0.0, 390.0, 5.0]);
        t.frames(5);
        assert_eq!(t.g.coords[&car], [0.0, 390.0, 5.0]);
    }

    #[test]
    fn whoever_dies_or_falls_off_has_a_car_again() {
        let mut t = Trial::new(play(true), now_is(Phase::On, Some(5_000), 1));
        t.frames(20);
        let (me, car) = (t.g.player.unwrap(), t.car());
        t.g.seated.clear();
        t.frames(40);
        assert!(t.g.seated.is_empty(), "one falls first");
        t.frames(60);
        assert_eq!(t.g.seated[&me], (car, -1));
        t.g.dead = true;
        t.frames(5);
        t.g.dead = false;
        t.g.seated.clear();
        t.frames(20);
        let new = t.car();
        assert!(new != car && t.g.deleted.contains(&car) && t.g.seated[&me] == (new, -1) && !t.g.frozen.contains(&new));
        assert!(far(t.g.coords[&new], [0.0, 380.0, 5.0]) < 1.0, "at the last gate: {:?}", t.g.coords[&new]);
        // A car the game does not make is asked for again.
        t.g.loaded_models.clear();
        t.g.existing.remove(&new);
        t.frames(5);
        assert!(t.r.car().is_none());
        t.g.loaded_models.insert(MODEL);
        t.frames(5);
        assert!(t.r.car().is_some());
    }

    #[test]
    fn cars_go_through_each_other_where_that_was_picked_and_around_who_is_put_back() {
        let other: Entity = [900, 0];
        let with = |solid: bool| {
            let mut t = Trial::new(play(solid), now_is(Phase::On, Some(5_000), 1));
            t.g.add_vehicle(other, 5, [30.0, 300.0, 5.0]);
            t.cars = Cars::with_copy(50, other);
            t.net.remotes.insert(3, crate::net::RemoteView { net: 3, seat: Some((50, -1)), ..Default::default() });
            t.frames(20);
            t
        };
        let through = |t: &Trial| t.g.through.iter().any(|p| p.0 == other || p.1 == other);
        let t = with(false);
        assert!(through(&t) && t.g.alphas[&other] == GHOST);
        let mut t = with(true);
        assert!(!through(&t));
        // Put back right where the player is: a ghost, and solid only once it is out of them.
        let car = t.car();
        let at = t.g.coords[&car];
        t.g.coords.insert(other, [at[0] + 1.0, at[1], at[2]]);
        t.frame();
        assert!(through(&t));
        t.frames(300);
        assert!(through(&t), "still in each other");
        t.g.coords.insert(other, [at[0] + 9.0, at[1], at[2]]);
        t.frame();
        assert!(!through(&t) && t.g.alphas[&other] == 255);
    }

    #[test]
    fn who_is_in_rolls_out_and_nobody_is_held_once_the_server_is_gone() {
        let mut t = Trial::new(play(false), now_is(Phase::On, Some(5_000), 10));
        t.frames(20);
        let car = t.car();
        t.g.velocities.insert(car, [0.0, 50.0, 0.0]);
        t.frames(60);
        let v = t.g.velocities[&car][1];
        assert!((10.0..30.0).contains(&v) && t.g.stills > 50, "{v}");
        assert!(!hand().act(true, b'E', true, t.now) && t.g.checkpoints.is_empty());
        t.net.state = ConnState::Connecting;
        t.g.seated.clear();
        t.frames(2);
        assert!(!t.r.is_on() && !t.g.existing.contains(&car));
    }
}
