//! Taking a car without the minigames: beside its doors it is unlocked, and at the wheel it asks
//! for no key and starts. What picks a lock stays elsewhere: a building's door, a safe, and a
//! car's boot, which is why a car is locked again as it was while the player stands behind it.
//!
//! What the title does (read in the checked build): the doors have a lock of their own; "needs a
//! key" is two other bits of the car, and the title offers to copy the key and does not start it
//! while either is set. It sets them on parked cars, also in the first moments of a new one, and
//! clears one of them once the car has run.

use std::collections::{BTreeMap, BTreeSet};

use crate::crowd::{Kind, Near};
use crate::natives::{Entity, Game};

const LOOK_EVERY_MS: u64 = 200;
/// How far from its middle a car is unlocked, and how far it is looked for.
const REACH_M: f32 = 4.5;
const LOOK_M: f32 = 9.0;
/// Behind a car: this far back from its middle, and no farther aside than this.
const BEHIND_M: f32 = 1.7;
const ASIDE_M: f32 = 1.4;
/// At the wheel this long with the engine still off: started. The title takes about a second.
const START_AFTER_MS: u64 = 1_200;
/// The title locks a new car again in its first moments: looked at for this long.
const WATCH_MS: u64 = 6_000;
/// The title's words for a door: none, unlocked.
const NONE: i32 = 0;
const UNLOCKED: i32 = 1;
const WHEEL: i32 = -1;

#[derive(Clone, Copy, Debug)]
struct Seat {
    car: Entity,
    since: u64,
    /// It runs, or was started for the player: from then on the engine is theirs.
    ran: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Theft {
    next: u64,
    /// The cars unlocked for the player, and how they were.
    opened: BTreeMap<Entity, i32>,
    seat: Option<Seat>,
    /// Those that stay locked ([`crate::homes`]).
    pub shut: BTreeSet<Entity>,
}

impl Theft {
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3]) {
        if now < self.next {
            return;
        }
        self.next = now + LOOK_EVERY_MS;
        match g.vehicle_of(ped) {
            Some(car) => self.seated(g, now, ped, car),
            None => {
                self.seat = None;
                self.on_foot(g, ped, at);
            }
        }
    }

    /// Whether a car asks for more than a hand on its door.
    pub fn is_locked(&self, g: &mut impl Game, car: Entity) -> bool {
        !self.shut.contains(&car) && (self.opened.contains_key(&car) || g.door_lock(car).is_some_and(|l| !matches!(l, NONE | UNLOCKED)))
    }

    /// Its lock is done for: it stays open, boot and all.
    pub fn force(&mut self, g: &mut impl Game, car: Entity) {
        self.opened.remove(&car);
        g.set_door_lock(car, UNLOCKED);
        free_key(g, car);
    }

    /// Everything as it was, for what is not the street.
    pub fn clear(&mut self, g: &mut impl Game) {
        for (car, lock) in std::mem::take(&mut self.opened) {
            g.set_door_lock(car, lock);
        }
        self.seat = None;
    }

    fn on_foot(&mut self, g: &mut impl Game, ped: Entity, at: [f32; 3]) {
        // The one being got into goes on opening whatever side it is seen from.
        let into = g.boarding(ped).and_then(|b| b.0).filter(|c| !self.shut.contains(c));
        if let Some(car) = into {
            self.open(g, car);
            free_key(g, car);
        }
        let Some(near) = g.streets(at, LOOK_M) else { return };
        let cars = || near.iter().filter(|c| c.kind == Kind::Vehicle && !c.train && !c.dead);
        for c in cars().filter(|c| beside(c, at)) {
            self.open(g, c.handle);
        }
        let stays = |car: Entity| into == Some(car) || cars().any(|c| c.handle == car && beside(c, at));
        let left: Vec<_> = self.opened.iter().filter(|(car, _)| !stays(**car)).map(|(c, l)| (*c, *l)).collect();
        for (car, lock) in left {
            self.opened.remove(&car);
            g.set_door_lock(car, lock);
        }
    }

    fn open(&mut self, g: &mut impl Game, car: Entity) {
        if self.shut.contains(&car) {
            return;
        }
        if let Some(lock) = g.door_lock(car).filter(|l| !matches!(*l, NONE | UNLOCKED)) {
            g.set_door_lock(car, UNLOCKED);
            // Locked again by the title in between: what it was at first is what it goes back to.
            if self.opened.insert(car, lock).is_none() {
                tracing::debug!("online: car {car:x?} unlocked for the player (it was {lock})");
            }
        }
    }

    fn seated(&mut self, g: &mut impl Game, now: u64, ped: Entity, car: Entity) {
        // Theirs now: it does not lock behind them. The others are far.
        self.opened.remove(&car);
        if g.in_seat(car, WHEEL) != Some(ped) {
            self.seat = None;
            return;
        }
        let seat = match self.seat {
            Some(s) if s.car == car => self.seat.insert(s),
            _ => self.seat.insert(Seat { car, since: now, ran: false }),
        };
        let held = now.saturating_sub(seat.since);
        if held <= WATCH_MS && free_key(g, car) {
            tracing::info!("online: car {car:x?} asks for no key any more");
        }
        if seat.ran {
            return;
        }
        match g.engine_waits(car) {
            Some(false) => seat.ran = true,
            Some(true) if held >= START_AFTER_MS => {
                seat.ran = true;
                g.engine_on(car);
                tracing::info!("online: car {car:x?} did not start by itself: started for the player");
            }
            _ => {}
        }
    }
}

/// Whether the car asked for a key, which it does no more.
fn free_key(g: &mut impl Game, car: Entity) -> bool {
    let asked = g.needs_key(car) == Some(true);
    if asked {
        g.free_key(car);
    }
    asked
}

/// Near enough to the car's doors, and not behind it, where its boot is.
fn beside(c: &Near, at: [f32; 3]) -> bool {
    within(c, at, REACH_M) && !behind(c, at)
}

pub(crate) fn within(c: &Near, at: [f32; 3], reach: f32) -> bool {
    (0..3).map(|k| (at[k] - c.pos[k]).powi(2)).sum::<f32>() <= reach * reach
}

pub(crate) fn behind(c: &Near, at: [f32; 3]) -> bool {
    let d = [at[0] - c.pos[0], at[1] - c.pos[1]];
    let (sin, cos) = c.heading.to_radians().sin_cos();
    let (ahead, aside) = (-d[0] * sin + d[1] * cos, d[0] * cos + d[1] * sin);
    ahead < -BEHIND_M && aside.abs() < ASIDE_M
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const ME: Entity = [1, 0];
    const CAR: Entity = [7, 0];

    /// A locked car at the origin that faces north and needs a key.
    fn parked() -> (FakeGame, Theft) {
        let mut g = FakeGame::default();
        g.player = Some(ME);
        g.street = vec![Near { handle: CAR, pos: [0.0; 3], heading: 0.0, ..crate::street::tests::a_car() }];
        g.locks.insert(CAR, 2);
        g.keyed.insert(CAR);
        g.stalled.insert(CAR);
        (g, Theft::default())
    }

    #[test]
    fn a_car_opens_beside_its_doors_and_keeps_its_lock_behind_and_far() {
        let (mut g, mut t) = parked();
        t.step(&mut g, 0, ME, [0.0, -8.0, 0.0]);
        assert_eq!(g.locks[&CAR], 2, "far");
        t.step(&mut g, 200, ME, [0.0, -3.0, 0.0]);
        assert_eq!(g.locks[&CAR], 2, "at the boot: its lock is picked");
        t.step(&mut g, 400, ME, [-1.6, 0.2, 0.0]);
        assert_eq!(g.locks[&CAR], 1, "at the driver's door");
        t.step(&mut g, 450, ME, [0.0, -3.0, 0.0]);
        assert_eq!(g.locks[&CAR], 1, "not each frame");
        t.step(&mut g, 600, ME, [0.0, -3.0, 0.0]);
        assert_eq!(g.locks[&CAR], 2, "back at the boot");
        t.step(&mut g, 800, ME, [1.6, 0.0, 0.0]);
        g.locks.insert(CAR, 4);
        t.step(&mut g, 1_000, ME, [1.6, 0.0, 0.0]);
        assert_eq!(g.locks[&CAR], 1, "the title locked it again");
    }

    #[test]
    fn a_forced_car_stays_open_all_around() {
        let (mut g, mut t) = parked();
        t.step(&mut g, 0, ME, [0.0, -3.0, 0.0]);
        assert!(t.is_locked(&mut g, CAR));
        t.force(&mut g, CAR);
        for (i, at) in [[0.0, -3.0, 0.0], [-1.6, 0.0, 0.0], [0.0, -3.0, 0.0], [0.0, -30.0, 0.0]].into_iter().enumerate() {
            t.step(&mut g, 200 * i as u64 + 200, ME, at);
            assert_eq!(g.locks[&CAR], 1);
        }
        assert!(!t.is_locked(&mut g, CAR) && g.keyed.is_empty());
        t.shut.insert(CAR);
        g.locks.insert(CAR, 2);
        assert!(!t.is_locked(&mut g, CAR), "one on its parking place is not to be forced");
    }

    #[test]
    fn one_that_stands_on_a_parking_place_stays_locked() {
        let (mut g, mut t) = parked();
        t.shut.insert(CAR);
        g.getting_in = Some((Some(CAR), -1));
        for now in [0, 200, 400] {
            t.step(&mut g, now, ME, [-1.6, 0.2, 0.0]);
        }
        assert!(g.locks[&CAR] == 2 && g.keyed.contains(&CAR));
    }

    #[test]
    fn behind_follows_the_way_the_car_faces() {
        let (g, _) = parked();
        let west = Near { heading: 90.0, ..g.street[0] };
        assert!(!beside(&west, [3.0, 0.0, 0.0]), "it faces west: its boot is east");
        assert!(beside(&west, [-3.0, 0.0, 0.0]));
        assert!(beside(&west, [0.0, -1.6, 0.0]));
    }

    #[test]
    fn at_the_wheel_no_key_is_asked_and_the_engine_starts_once() {
        let (mut g, mut t) = parked();
        t.step(&mut g, 0, ME, [-1.6, 0.0, 0.0]);
        g.getting_in = Some((Some(CAR), -1));
        t.step(&mut g, 200, ME, [-1.6, 0.0, 0.0]);
        assert!(g.keyed.is_empty(), "before the seat, so that nothing is offered there");
        g.getting_in = None;
        g.seated.insert(ME, (CAR, -1));
        g.keyed.insert(CAR);
        t.step(&mut g, 1_000, ME, [0.0; 3]);
        assert!(g.keyed.is_empty(), "locked again by the title");
        assert!(g.log.is_empty(), "the title has its chance to start it");
        t.step(&mut g, 2_400, ME, [0.0; 3]);
        assert_eq!(g.log, [format!("engine {CAR:?}")]);
        // Turned off by the player: it stays off.
        t.step(&mut g, 9_000, ME, [0.0; 3]);
        assert_eq!(g.log.len(), 1);
        assert_eq!(g.locks[&CAR], 1);
        g.seated.clear();
        t.step(&mut g, 9_200, ME, [-1.6, 0.0, 0.0]);
        t.step(&mut g, 9_400, ME, [0.0, -40.0, 0.0]);
        assert_eq!(g.locks[&CAR], 1, "the car they took stays open");
    }

    #[test]
    fn a_passenger_starts_nothing_and_a_broken_engine_stays_off() {
        let (mut g, mut t) = parked();
        g.seated.insert(ME, (CAR, 0));
        t.step(&mut g, 0, ME, [0.0; 3]);
        t.step(&mut g, 2_000, ME, [0.0; 3]);
        assert!(g.log.is_empty() && g.keyed.contains(&CAR));
        g.seated.insert(ME, (CAR, -1));
        g.stalled.clear();
        t.step(&mut g, 4_000, ME, [0.0; 3]);
        t.step(&mut g, 6_000, ME, [0.0; 3]);
        assert!(g.log.is_empty());
    }

    #[test]
    fn away_from_the_street_every_lock_is_as_it_was() {
        let (mut g, mut t) = parked();
        t.step(&mut g, 0, ME, [1.6, 0.0, 0.0]);
        t.clear(&mut g);
        assert_eq!(g.locks[&CAR], 2);
    }
}
