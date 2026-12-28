//! Riding with someone. The game's own way into a vehicle is for its wheel, and pulls out whoever
//! is there; for the first 1.7 s it does not even say which vehicle it is for. So the button beside
//! a vehicle another player drives is taken here: a free seat beside them, by the door while it
//! stands, at once when it moves. What the game starts all the same is ended, and once seated the
//! seat is held: the game keeps moving the player to the wheel.
//!
//! What was seen to work in the game, and the numbers: VI:MP's `client/passenger.h` and
//! `client/paxleave.h`, sixm's `ride.rs` (FasterMP), GPL-3.0-or-later.

use crate::natives::{Entity, Game};

/// The actions that get the player into a vehicle, and out.
pub(crate) const ENTER: u32 = 0xCEFD_9220;
pub(crate) const EXIT: u32 = crate::clothes::joaat("input_", "veh_exit");

/// How near a vehicle is for the button (m, from its middle), and the farthest it may be after.
pub(crate) const REACH_M: f32 = 6.0;
const GONE_M: f32 = 15.0;
/// Moving faster than this (m/s) nobody walks to its door.
const STANDS_MPS: f32 = 1.0;
/// By the door this long at most: some bodies have no way of climbing in.
const WALK_MS: u64 = 5_000;
/// The button again after this: at once.
const AGAIN_MS: u64 = 250;
/// Getting out: ordered again after this, put out after that, given up after that.
const OUT_AGAIN_MS: u64 = 1_500;
const OUT_PULL_MS: u64 = 250;
const PUT_OUT_MS: u64 = 4_000;
const OUT_OVER_MS: u64 = 7_000;
/// The flags of the order: by the door, jumping, put beside it.
const BY_DOOR: i32 = 0;
const JUMP: i32 = 4_160;
const BESIDE: i32 = 16;
const JUMP_MPS: f32 = 4.0;
/// Out of one that goes faster than this without the button is thrown out; back in within this.
const THROWN_MPS: f32 = 3.0;
const THROWN_MS: u64 = 8_000;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Leave {
    since: u64,
    ordered: u64,
    last: bool,
}

/// The seat the player has beside someone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    car: Entity,
    net: u16,
    seat: i32,
    since: u64,
    sat: bool,
    leave: Option<Leave>,
    /// Out of a vehicle that goes on, without having asked for it.
    thrown: Option<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct Ride {
    held: Option<Held>,
    stops: u32,
}

impl Ride {
    /// The vehicle and the seat, from the button until out.
    pub fn seat(&self) -> Option<(Entity, i32)> {
        self.held.map(|h| (h.car, h.seat))
    }

    /// Into a seat beside the driver.
    pub fn start(&mut self, g: &mut impl Game, now: u64, ped: Entity, (net, car): (u16, Entity), seat: i32, walk: bool) {
        let walk = walk && speed(g, car) <= STANDS_MPS;
        g.clear_tasks(ped);
        if walk {
            g.get_in(ped, car, seat);
        } else {
            g.put_in_seat(ped, car, seat);
        }
        tracing::info!("online: riding: into seat {seat} of vehicle {net}, {}", if walk { "by the door" } else { "at once" });
        g.no_shuffle(ped, true);
        self.held = Some(Held { car, net, seat, since: now, sat: false, leave: None, thrown: None });
    }

    fn drop(&mut self, g: &mut impl Game, ped: Entity, why: &str) {
        if let Some(h) = self.held.take() {
            tracing::info!("online: riding: no more in vehicle {} ({why}), the game stopped {} times", h.net, self.stops);
            g.no_shuffle(ped, false);
            self.stops = 0;
        }
    }

    pub fn clear(&mut self) {
        *self = Ride::default();
    }

    /// The vehicle the player was thrown out of and goes back into.
    pub fn thrown_from(&self) -> Option<Entity> {
        self.held.filter(|h| h.thrown.is_some()).map(|h| h.car)
    }

    /// Out of the vehicle someone else drives, without the button, while it goes: what threw the
    /// player out is not in the driver's game. Back in, once up: seating someone who falls can
    /// fault in the game (FasterMP, `world.rs`). True: it is dealt with.
    pub fn thrown(&mut self, g: &mut impl Game, now: u64, ped: Entity, whole: impl Fn(u16) -> bool) -> bool {
        let Some(h) = &mut self.held else { return false };
        let Some(since) = h.thrown else {
            let goes = h.sat && h.leave.is_none() && speed(g, h.car) > THROWN_MPS;
            let near = g.coords(ped).zip(g.coords(h.car)).is_some_and(|(a, b)| apart(a, b) < GONE_M);
            if !goes || !near || g.is_dead(ped) || !whole(h.net) {
                return false;
            }
            h.thrown = Some(now);
            tracing::info!("online: riding: thrown out of vehicle {}, not by its driver's game: back in", h.net);
            return true;
        };
        let up = |g: &mut _| {
            let gait = Game::gait(g, ped);
            !gait.ragdoll && !gait.falling
        };
        let lost = now.saturating_sub(since) >= THROWN_MS || g.is_dead(ped) || !whole(h.net) || !g.entity_exists(h.car);
        if lost || g.in_seat(h.car, h.seat).is_some_and(|p| p != ped) {
            h.thrown = None;
            return false;
        }
        if up(g) {
            let (car, seat) = (h.car, h.seat);
            g.clear_tasks(ped);
            g.put_in_seat(ped, car, seat);
        }
        true
    }

    /// On foot. True: still on the way in, the button is not for another.
    pub fn on_foot(&mut self, g: &mut impl Game, now: u64, ped: Entity, pressed: bool) -> bool {
        let Some(h) = self.held else { return false };
        if h.sat || g.is_dead(ped) || !g.entity_exists(h.car) {
            self.drop(g, ped, "out");
            return false;
        }
        let far = match (g.coords(ped), g.coords(h.car)) {
            (Some(a), Some(b)) => apart(a, b),
            _ => f32::MAX,
        };
        if far > GONE_M {
            self.drop(g, ped, "it is gone");
            return false;
        }
        let waited = now.saturating_sub(h.since);
        // For the wheel after all, or pulling the driver out already.
        let astray = g.boarding(ped).is_some_and(|b| b.1 == -1) || g.pulls(ped, false);
        let late = waited >= WALK_MS || speed(g, h.car) > STANDS_MPS;
        if late && far > REACH_M && !astray {
            self.drop(g, ped, "the player walked off");
            return false;
        }
        if astray || late || pressed && waited >= AGAIN_MS {
            if g.in_seat(h.car, h.seat).is_some_and(|p| p != ped) {
                g.clear_tasks(ped);
                self.drop(g, ped, "someone took the seat");
                return false;
            }
            g.clear_tasks(ped);
            g.put_in_seat(ped, h.car, h.seat);
            if astray {
                self.stops += 1;
            }
        }
        true
    }

    /// In a vehicle someone else drives (`driven`), or in any.
    pub fn aboard(&mut self, g: &mut impl Game, now: u64, ped: Entity, (net, car): (u16, Entity), seat: Option<i32>, driven: bool) {
        if self.held.is_some_and(|h| h.car != car) {
            self.drop(g, ped, "in another");
        }
        if !driven || g.is_dead(ped) {
            return self.drop(g, ped, "nobody else at the wheel");
        }
        let Some(h) = &mut self.held else {
            // Seated some other way: held all the same.
            if let Some(seat) = seat.filter(|s| *s >= 0) {
                g.no_shuffle(ped, true);
                self.held = Some(Held { car, net, seat, since: now, sat: true, leave: None, thrown: None });
            }
            return;
        };
        h.sat = true;
        h.thrown = None;
        // Another seat, by the game or by us.
        if let Some(s) = seat.filter(|s| *s >= 0) {
            h.seat = s;
        }
        let pulls = g.pulls(ped, true);
        if g.pressed(EXIT) && h.leave.is_none() {
            h.leave = Some(Leave { since: now, ordered: 0, last: false });
        }
        if let Some(l) = &mut h.leave {
            let t = now.saturating_sub(l.since);
            if t >= OUT_OVER_MS {
                h.leave = None;
                return;
            }
            let since = now.saturating_sub(l.ordered);
            let last = t >= PUT_OUT_MS;
            if l.ordered == 0 || since >= OUT_AGAIN_MS || last && !l.last || pulls && since >= OUT_PULL_MS {
                (l.ordered, l.last) = (now, last);
                if pulls {
                    g.clear_tasks(ped);
                }
                let how = if last { BESIDE } else if speed(g, car) > JUMP_MPS { JUMP } else { BY_DOOR };
                g.leave(ped, car, how);
            }
            return;
        }
        if (pulls || seat == Some(-1)) && g.in_seat(car, h.seat).is_none_or(|p| p == ped) {
            g.clear_tasks(ped);
            g.put_in_seat(ped, car, h.seat);
            self.stops += 1;
        }
    }
}

fn speed(g: &mut impl Game, car: Entity) -> f32 {
    g.velocity(car).unwrap_or_default().iter().map(|v| v * v).sum::<f32>().sqrt()
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
