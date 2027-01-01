//! What stands on the parking places of the homes: each game makes its own copy of every vehicle the
//! server says is there ([`seventh_house::talk::Push::Stands`]), still, locked and unharmed. None of
//! them is shared as the street's vehicles are, so none goes when a player does.
//!
//! Someone with the keys takes one: the copy that stands there becomes the vehicle they drive, and
//! the one they leave on a place becomes its copy.

use std::collections::{BTreeMap, BTreeSet};

use seventh_house::base64;
use seventh_house::edit::GARAGE_RING_M;
use seventh_house::page::Mode;
use seventh_house::talk::{self, Fetched, Home, ParkIn, Pick, Stand};
use seventh_house::vehicles;
use seventh_proto::condition::Condition;

use super::calls::For;
use super::garage::{Park, flat, has_keys};
use super::page::Desk;
use super::{Homes, near, tell, xyz};
use crate::condition::{self, Change};
use crate::crowd::Kind;
use crate::engine::PedTask;
use crate::natives::{Entity, Game};

/// Made this near, taken away beyond that.
const MAKE_M: f32 = 90.0;
const GONE_M: f32 = 120.0;
/// At once, the nearest first.
const MOST: usize = 24;
const LOOK_EVERY_MS: u64 = 200;
/// As in `garage.rs`: its paint, and seen, only then; then it finds its wheels and is held.
const PAINT_MS: u64 = 1_500;
const SEEN_MS: u64 = 1_800;
const HELD_MS: u64 = 3_600;
const MAKES_MS: u64 = 25_000;
const AGAIN_MS: u64 = 30_000;
const OVER_GROUND_M: f32 = 0.7;
/// Under its place by this much: it fell through the ground.
const FELL_M: f32 = 2.0;
/// One of the street this near the middle of a place is on it.
const ON_IT_M: f32 = 2.6;
/// Left there by the player: the server says so by then, or it was not kept.
const SAID_MS: u64 = 20_000;
/// A driver is on a place, and someone on foot beside what stands there.
const DRIVES_ON_M: f32 = 2.2;
const BESIDE_M: f32 = 3.4;
/// The title's words for a door ([`crate::theft`]): unlocked, locked.
pub(super) const UNLOCKED: i32 = 1;
pub(super) const LOCKED: i32 = 2;
/// It rests on its wheels, and can be looked at.
const SETTLED_MS: u64 = 2_400;

#[derive(Debug)]
pub(super) struct Body {
    at: [f32; 4],
    look: u32,
    state: Condition,
    since: u64,
    ticket: Option<u32>,
    /// The vehicle, and since when.
    car: Option<(Entity, u64)>,
    painted: bool,
    seen: bool,
    held: bool,
    /// How its doors are.
    lock: i32,
    /// The server has not spoken of it yet.
    until: Option<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct Stands {
    all: Vec<Stand>,
    bodies: BTreeMap<i64, Body>,
    /// Creations nobody waits for any more.
    orphans: Vec<u32>,
    later: BTreeMap<i64, u64>,
    look_at: u64,
}

fn state_of(text: &str) -> Condition {
    base64::decode(text).and_then(|b| Condition::decode(&b)).unwrap_or_default()
}

fn place(homes: &[Home], home: i64, spot: u8) -> Option<[f32; 4]> {
    homes.iter().find(|h| h.id == home)?.site.as_ref()?.spots.get(usize::from(spot)).copied()
}

impl Stands {
    pub fn set(&mut self, all: Vec<Stand>) {
        self.all = all;
        self.look_at = 0;
    }

    /// The vehicles that stand here in this game.
    pub fn cars(&self) -> BTreeSet<Entity> {
        self.bodies.values().filter_map(|b| b.car).map(|c| c.0).collect()
    }

    /// Nothing stands any more: the player leaves, or another world begins.
    pub fn clear(&mut self, g: &mut impl Game) {
        for (_, b) in std::mem::take(&mut self.bodies) {
            self.drop_body(g, b);
        }
        self.all.clear();
        self.later.clear();
    }

    /// The world went with all of them.
    pub fn world_gone(&mut self) {
        self.bodies.clear();
        self.orphans.clear();
        self.later.clear();
    }

    fn drop_body(&mut self, g: &mut impl Game, b: Body) {
        self.orphans.extend(b.ticket);
        if let Some((car, _)) = b.car {
            g.hide_vehicle(car, true);
            g.delete_vehicle(car);
        }
    }

    /// The vehicle the player just left on a place: it stays there.
    pub fn adopt(&mut self, g: &mut impl Game, now: u64, id: i64, car: Entity, at: [f32; 4]) {
        g.keep_vehicle(car, true);
        g.set_door_lock(car, LOCKED);
        g.free_lights(car);
        for off in [Change::Engine(false), Change::Horn(false)] {
            g.change(car, off);
        }
        g.freeze(car, false);
        let body = Body { at, look: 0, state: Condition::default(), since: now, ticket: None, car: Some((car, now)), painted: true, seen: true, held: false, lock: LOCKED, until: Some(now + SAID_MS) };
        if let Some(old) = self.bodies.insert(id, body) {
            self.drop_body(g, old);
        }
    }

    /// The one that stands here, for whom the server let take it.
    pub fn give(&mut self, g: &mut impl Game, id: i64) -> Option<Entity> {
        if !self.bodies.get(&id)?.seen {
            return None;
        }
        let (car, _) = self.bodies.remove(&id)?.car?;
        if !g.entity_exists(car) {
            return None;
        }
        g.keep_vehicle(car, false);
        g.set_door_lock(car, UNLOCKED);
        g.freeze(car, false);
        Some(car)
    }

    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, pos: [f32; 3], homes: &[Home]) {
        self.orphans.retain(|&t| match g.poll_ped(t) {
            PedTask::Waiting => true,
            PedTask::Refused => false,
            PedTask::Done(e) => {
                g.delete_vehicle(e);
                false
            }
        });
        if self.bodies.is_empty() && self.all.is_empty() {
            return;
        }
        // Whatever the title makes of the lock, nobody gets in one.
        if let Some((Some(car), _)) = g.boarding(ped).filter(|b| b.0.is_some_and(|c| self.has(c))) {
            tracing::debug!("online: homes: {car:x?} stands on a parking place: not to be got into");
            g.clear_tasks(ped);
        }
        if let Some(car) = g.vehicle_of(ped).filter(|c| self.has(*c)) {
            g.leave(ped, car, super::garage::AT_ONCE);
        }
        if now >= self.look_at {
            self.look_at = now + LOOK_EVERY_MS;
            self.look(g, now, pos, homes);
        }
        let mut failed = Vec::new();
        for (id, b) in &mut self.bodies {
            if !b.step(g, now) {
                failed.push(*id);
            }
        }
        for id in failed {
            tracing::warn!("online: homes: vehicle {id} of a parking place was not made, later again");
            let b = self.bodies.remove(&id);
            b.into_iter().for_each(|b| self.drop_body(g, b));
            self.later.insert(id, now + AGAIN_MS);
        }
    }

    fn has(&self, car: Entity) -> bool {
        self.bodies.values().any(|b| b.car.is_some_and(|c| c.0 == car))
    }

    /// Which are to be here.
    fn look(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3], homes: &[Home]) {
        let off = |at: [f32; 4]| near(xyz(at), pos);
        let mut told: Vec<(&Stand, [f32; 4])> = self.all.iter().filter_map(|s| Some((s, place(homes, s.home, s.spot)?))).collect();
        told.sort_by(|a, b| off(a.1).total_cmp(&off(b.1)));
        for (s, _) in &told {
            if let Some(b) = self.bodies.get_mut(&s.car) {
                b.until = None;
            }
        }
        let mut stays = |id: &i64, b: &Body| {
            let there = told.iter().take(MOST).any(|(s, at)| s.car == *id && *at == b.at);
            (there || b.until.is_some_and(|t| now < t)) && off(b.at) < GONE_M && b.car.is_none_or(|c| g.entity_exists(c.0))
        };
        let gone: Vec<i64> = self.bodies.iter().filter(|(id, b)| !stays(id, b)).map(|b| *b.0).collect();
        // One at a time: the nearest first.
        let next = told
            .iter()
            .take(MOST)
            .find(|(s, at)| off(*at) < MAKE_M && !self.bodies.contains_key(&s.car) && self.later.get(&s.car).is_none_or(|t| now >= *t))
            .filter(|_| self.bodies.values().all(|b| b.seen))
            .map(|(s, at)| ((*s).clone(), *at));
        for id in gone {
            let b = self.bodies.remove(&id);
            b.into_iter().for_each(|b| self.drop_body(g, b));
        }
        if let Some((s, at)) = next
            && clear_place(g, at)
            && g.request_model(s.model)
        {
            self.bodies.insert(s.car, Body::make(g, now, &s, at, LOCKED));
        }
    }
}

impl Body {
    /// Its model is there.
    pub(super) fn make(g: &mut impl Game, now: u64, s: &Stand, at: [f32; 4], lock: i32) -> Body {
        let ticket = g.start_vehicle(s.model, [at[0], at[1], at[2] + OVER_GROUND_M], at[3]);
        Body { at, look: s.look, state: state_of(&s.state), since: now, ticket, car: None, painted: false, seen: false, held: false, lock, until: None }
    }

    pub(super) fn car(&self) -> Option<Entity> {
        self.car.map(|c| c.0)
    }

    /// The vehicle, or the creation it is still waited from.
    pub(super) fn parts(self) -> (Option<Entity>, Option<u32>) {
        (self.car.map(|c| c.0), self.ticket)
    }

    pub(super) fn is_settled(&self, now: u64) -> bool {
        self.seen && self.car.is_some_and(|c| now.saturating_sub(c.1) >= SETTLED_MS)
    }

    /// False: it was not made.
    pub(super) fn step(&mut self, g: &mut impl Game, now: u64) -> bool {
        let Some((car, made)) = self.car else {
            match self.ticket.map(|t| g.poll_ped(t)) {
                Some(PedTask::Done(car)) => {
                    g.keep_vehicle(car, true);
                    g.hide_vehicle(car, true);
                    (self.ticket, self.car) = (None, Some((car, now)));
                }
                Some(PedTask::Waiting) => return now.saturating_sub(self.since) < MAKES_MS,
                Some(PedTask::Refused) | None => {
                    self.ticket = None;
                    return false;
                }
            }
            return true;
        };
        let age = now.saturating_sub(made);
        if !self.painted && age >= PAINT_MS {
            self.painted = true;
            g.apply_preset(car, self.look);
            if let Some(have) = g.condition(car, 0, None) {
                condition::changes(&have, &self.state, None).into_iter().for_each(|c| g.change(car, c));
            }
        }
        if !self.seen && age >= SEEN_MS {
            self.seen = true;
            g.hide_vehicle(car, false);
            g.set_door_lock(car, self.lock);
        }
        if !self.held && age >= HELD_MS {
            self.held = true;
            if g.coords(car).is_some_and(|p| p[2] < self.at[2] - FELL_M) {
                g.set_coords_no_offset(car, [self.at[0], self.at[1], self.at[2] + OVER_GROUND_M]);
            }
            // The title may have changed the lock of a new one in its first moments.
            g.set_door_lock(car, self.lock);
            g.freeze(car, true);
        }
        true
    }
}

/// Whether one can be made there. An empty one of the street goes; what someone drives, or another
/// player's, is waited for.
fn clear_place(g: &mut impl Game, at: [f32; 4]) -> bool {
    let Some(all) = g.streets(xyz(at), ON_IT_M + 6.0) else { return true };
    let on = all.iter().filter(|n| n.kind == Kind::Vehicle && near(n.pos, xyz(at)) < ON_IT_M);
    let mut free = true;
    for n in on {
        let taken = n.mission || n.train || all.iter().any(|p| p.ride.is_some_and(|r| r.vehicle == n.handle));
        if !taken {
            g.delete_vehicle(n.handle);
        }
        free = false;
    }
    free
}

impl Homes {
    /// The places the player may use, and what stands on each.
    fn places(&self) -> impl Iterator<Item = (&Home, u8, [f32; 4], Option<&Stand>)> {
        let stands = &self.stands.all;
        self.all.iter().filter(|h| has_keys(h)).flat_map(move |h| {
            let spots = h.site.iter().flat_map(|s| s.spots.iter().copied()).enumerate();
            spots.map(move |(n, at)| (h, n as u8, at, stands.iter().find(|s| s.home == h.id && usize::from(s.spot) == n)))
        })
    }

    /// The free ones, for who comes with a vehicle.
    pub(super) fn place_rings(&self) -> impl Iterator<Item = crate::rings::Spot> + '_ {
        let drives = self.rides.is_some();
        self.places().filter(move |p| drives && p.3.is_none()).map(|p| (xyz(p.2), GARAGE_RING_M))
    }

    /// What the key does on a parking place: at the wheel the vehicle is left there, on foot the one
    /// that stands there is taken.
    pub(super) fn at_place(&mut self, g: &mut impl Game, now: u64, ped: Entity, feet: [f32; 3], acted: bool, d: &mut Desk) -> Option<String> {
        if d.mode() != Mode::None || !self.garage.idle() {
            return None;
        }
        if let Some(car) = g.vehicle_of(ped) {
            let (home, spot, at) = self.places().find(|p| p.3.is_none() && flat(p.2, feet) < DRIVES_ON_M).map(|p| (p.0.id, p.1, p.2))?;
            if g.in_seat(car, crate::cars::DRIVER.into()) != Some(ped) {
                return None;
            }
            if acted {
                match self.rides {
                    Some((c, Some(net))) if c == car => {
                        self.garage.hold(g, car, Some(Park { at, id: 0 }));
                        self.calls.ask(talk::GARAGE_IN, &ParkIn { home, net, spot: Some(spot) }, For::Parked { car, enters: false }, now);
                        return None;
                    }
                    _ => tell("Réessaie dans un instant."),
                }
            }
            return Some("Garer ce véhicule ici".into());
        }
        let (home, at, car, model) =
            self.places().filter(|p| flat(p.2, feet) < BESIDE_M).find_map(|p| Some((p.0.id, p.2, p.3?.car, p.3?.model)))?;
        if acted {
            self.garage.comes_out(at);
            self.calls.ask(talk::GARAGE_OUT, &Pick { home, car }, For::Fetched { n: 0 }, now);
        }
        Some(format!("Prendre : {}", vehicles::name(model)))
    }

    /// The server let the player take it: the one that stands here, if it does.
    pub(super) fn taken_out(&mut self, g: &mut impl Game, now: u64, ped: Entity, f: Fetched) -> Result<(), String> {
        let Some(car) = self.stands.give(g, f.car) else {
            self.garage.make(f, now);
            return Ok(());
        };
        g.put_in_seat(ped, car, crate::cars::DRIVER.into());
        g.engine_on(car);
        self.garage.driven(f.car, car, now);
        Ok(())
    }
}
