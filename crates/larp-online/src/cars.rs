//! Vehicles everyone sees. The one the player drives is claimed from the server and its poses sent;
//! the others' are made here and driven after theirs; the riders of all of them are put in their
//! seats ([`crate::remotes`]). Who sits down at the wheel of someone else's vehicle takes it over.
//!
//! A copy near the player is moved by its speed, so that its wheels turn and its springs work: the
//! speed of the pose and a pull toward it, its own up and down while it stands on its wheels; its
//! angles are written only when they are off. The game does not move a copy farther than about
//! 30 m that way: those are placed. Rules and numbers from VI:MP's `client/vimp.cpp`
//! (`driveVehicle`) and `client/passenger.h`, and sixm's `ride.rs` (FasterMP), GPL-3.0-or-later.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

use seventh_proto::{ENTITY_VEHICLE, EVENT_ENTER_VEHICLE, EVENT_LEAVE_VEHICLE, Model, NODE_MODEL, NODE_VEHICLE, Pose, turn};

use crate::condition::{Change, Shown, Told};
use crate::crowd::{Kind, Near};
use seventh_proto::NODE_CONDITION;
use seventh_proto::condition::Condition;
use crate::engine::PedTask;
use crate::natives::{Entity, Game};
use crate::net::Outgoing;
use crate::remotes::Bin;
use crate::ride::{self, Ride};
use crate::street::NEW_AT_ONCE;

pub const DRIVER: i8 = -1;

static HOP_IN: AtomicBool = AtomicBool::new(false);

/// `/monter`: into the vehicle of the player beside.
pub(crate) fn ask_in() {
    HOP_IN.store(true, Ordering::Relaxed);
}

pub(crate) fn asked_in() -> bool {
    HOP_IN.swap(false, Ordering::Relaxed)
}

/// The poses of what moves, and of what stands.
const MOVES_EVERY_MS: u64 = 33;
/// The one the player is in, with another player close.
const CLOSE_EVERY_MS: u64 = 15;
const STREET_EVERY_MS: u64 = 80;
const STANDS_EVERY_MS: u64 = 1_000;
/// A vehicle left behind this far is no longer shared.
const LEFT_BEHIND_M: f32 = 280.0;
/// Vehicles of the player's that stay in the world.
const MINE_KEPT: usize = 4;
const TAKE_EVERY_MS: u64 = 1_000;
/// A claim not answered by then is made again.
const CLAIM_AGAIN_MS: u64 = 5_000;
/// One only just made is out of sight and empty for this long: it takes its paint and parts then,
/// after the first, and a ped put into it too soon can fault.
const PAINT_MS: u64 = 1_500;
const NEW_MS: u64 = 1_700;
const BOARD_EVERY_MS: u64 = 1_500;
/// How near a vehicle is for [`Cars::hop_in`].
const HOP_IN_M: f32 = 8.0;
const MODEL_WAIT_MS: u64 = 20_000;
const RETRY_MS: u64 = 5_000;
const ENGINE_EVERY_MS: u64 = 5_000;
/// The game forgets now and then whose wheel it is.
const KEEP_EVERY_MS: u64 = 2_000;
/// How often the state of the vehicle driven is read, of the player's others, and of one of the
/// street's, each in turn.
const STATE_MS: u64 = 100;
const STATE_STANDS_MS: u64 = 1_000;
const STATE_STREET_MS: u64 = 100;

/// Someone else's vehicle, as the server has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarInfo {
    pub net: u16,
    pub model: Option<Model>,
    /// Where it was a moment ago, between two known poses.
    pub pose: Option<Pose>,
    /// Where it is now, as far as its last speed says.
    pub ahead: Option<Pose>,
    pub condition: Option<Condition>,
}

/// What the tick knows of vehicles this frame.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// Grows with each connection: what was claimed before is not known to the server any more.
    pub session: u32,
    /// The claims answered: my number, the network id.
    pub mine: BTreeMap<u16, u16>,
    pub owned: BTreeSet<u16>,
    pub cars: Vec<CarInfo>,
    /// The other players in vehicles: player, vehicle, seat.
    pub riders: Vec<(u16, u16, i8)>,
    /// The vehicles with anyone at the wheel, the people of the street too.
    pub driven: BTreeSet<u16>,
    /// How many people of the street the others share.
    pub passers: usize,
}

impl View {
    fn rider(&self, car: u16, seat: i8) -> bool {
        self.riders.iter().any(|r| (r.1, r.2) == (car, seat))
    }
}

/// One the player drove.
#[derive(Debug)]
struct Mine {
    car: Entity,
    local: u16,
    net: Option<u16>,
    asked_at: u64,
    model: Model,
    said: bool,
    sent: Option<(Pose, u64)>,
    used_at: u64,
    /// One of the game's own traffic, shared while others are near ([`crate::street`]).
    street: bool,
    told: Told,
    read_at: u64,
}

#[derive(Debug, Default)]
struct Copy {
    car: Option<Entity>,
    /// Made here, not one of this game's own.
    made: bool,
    made_at: u64,
    /// May be sat in.
    ready: bool,
    task: Option<u32>,
    wheels: Wheels,
    asked_at: Option<u64>,
    next_try: u64,
    engine_at: Option<u64>,
    /// The wheel is its driver's alone since then.
    kept_at: Option<u64>,
    /// Has the paint and parts it should.
    painted: bool,
    shown: Shown,
}

#[derive(Debug, Default)]
pub struct Cars {
    /// Another player is close: the one ridden in is sent more often.
    pub close: bool,
    mine: Vec<Mine>,
    copies: BTreeMap<u16, Copy>,
    orphans: Vec<u32>,
    bin: Bin,
    session: u32,
    next_local: u16,
    /// What the server was told of where the player sits.
    seat: Option<(u16, i8)>,
    took_at: Option<u64>,
    boarded_at: Option<u64>,
    ride: Ride,
    /// The way in the others were told of.
    way: Option<(u16, i8)>,
    /// When one of the street's was last read.
    street_read_at: u64,
    /// Sat, and the others were not told of getting out.
    sat: bool,
    /// The network ids of the people shared: not vehicles, and not to be given back here.
    pub people: BTreeSet<u16>,
    pub made: u32,
    pub taken: u32,
}

impl Cars {
    /// This game's vehicle for the server's `net`.
    pub fn handle(&self, net: u16) -> Option<Entity> {
        let mine = self.mine.iter().find(|m| m.net == Some(net)).map(|m| m.car);
        mine.or_else(|| self.copies.get(&net).filter(|c| c.ready).and_then(|c| c.car))
    }

    #[cfg(test)]
    pub(crate) fn net_of_first(&self) -> Option<u16> {
        self.mine.first().and_then(|m| m.net)
    }

    /// The others' vehicles that show here.
    pub fn shown(&self) -> usize {
        self.copies.values().filter(|c| c.ready).count()
    }

    /// This street's own that the others see.
    pub fn street(&self) -> impl Iterator<Item = Entity> + '_ {
        self.mine.iter().filter(|m| m.street).map(|m| m.car)
    }

    /// Whether it is the player's or someone else's: not of the street.
    pub fn has(&self, car: Entity) -> bool {
        self.mine.iter().any(|m| m.car == car && !m.street) || self.copies.values().any(|c| c.car == Some(car))
    }

    /// Whether the others see it as one of this street's.
    pub fn shares(&self, car: Entity) -> bool {
        self.mine.iter().any(|m| m.car == car && m.street)
    }

    /// The vehicles of the street the others are to see: these, and no other any more.
    pub fn share(&mut self, g: &mut impl Game, now: u64, street: &[Near], out: &mut Vec<Outgoing>) {
        self.mine.retain(|m| {
            let stays = !m.street || street.iter().any(|n| n.handle == m.car);
            if !stays {
                out.extend(m.net.map(|net| Outgoing::Release { net }));
            }
            stays
        });
        let new: Vec<&Near> = street.iter().filter(|n| !self.mine.iter().any(|m| m.car == n.handle)).take(NEW_AT_ONCE).collect();
        for n in new {
            self.claim(g, now, n.handle, n.model, true, out);
        }
    }

    fn claim(&mut self, g: &mut impl Game, now: u64, car: Entity, model: u64, street: bool, out: &mut Vec<Outgoing>) {
        self.next_local = self.next_local.wrapping_add(1).max(1);
        let local = self.next_local;
        out.push(Outgoing::Claim { local, kind: ENTITY_VEHICLE });
        let model = Model { model, look: g.preset(car).unwrap_or(0) };
        self.mine.push(Mine { car, local, net: None, asked_at: now, model, said: false, sent: None, used_at: now, street, told: Told::default(), read_at: 0 });
    }

    pub(crate) fn net_of(&self, car: Entity) -> Option<u16> {
        let mine = self.mine.iter().find(|m| m.car == car).map(|m| m.net);
        mine.unwrap_or_else(|| self.copies.iter().find(|c| c.1.car == Some(car)).map(|c| *c.0))
    }

    /// Out of the world: the copies go.
    pub fn clear(&mut self, g: &mut impl Game) {
        for (_, c) in std::mem::take(&mut self.copies) {
            self.orphans.extend(c.task);
            if let Some(car) = c.car.filter(|_| c.made) {
                g.delete_vehicle(car);
            }
        }
        // The game may have its own back.
        for m in std::mem::take(&mut self.mine) {
            if !m.street && g.entity_exists(m.car) {
                g.let_go(m.car);
            }
        }
        self.seat = None;
        self.ride.clear();
        (self.way, self.sat) = Default::default();
    }

    /// The creations nobody waits for any more. Every frame, whatever goes on.
    pub fn sweep(&mut self, g: &mut impl Game, now: u64) {
        self.bin.due(now).for_each(|e| g.delete_vehicle(e));
        self.orphans.retain(|&t| match g.poll_ped(t) {
            PedTask::Waiting => true,
            PedTask::Refused => false,
            PedTask::Done(e) => {
                g.delete_vehicle(e);
                false
            }
        });
    }

    /// One frame. `at`: where the player is.
    pub fn update(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], view: &View, out: &mut Vec<Outgoing>) {
        self.claims(g, now, ped, at, view, out);
        let riding = g.vehicle_of(ped);
        self.copies(g, now, ped, at, riding, view);
        self.sit(g, now, ped, at, riding, view, out);
        self.send(g, now, riding, out);
        self.tell_states(g, now, ped, riding, out);
    }

    /// The state of mine, when it changed.
    fn tell_states(&mut self, g: &mut impl Game, now: u64, ped: Entity, riding: Option<Entity>, out: &mut Vec<Outgoing>) {
        let turn = now.saturating_sub(self.street_read_at) >= STATE_STREET_MS;
        let street = self.mine.iter().filter(|m| turn && m.street && m.net.is_some()).min_by_key(|m| m.read_at).map(|m| m.car);
        if street.is_some() {
            self.street_read_at = now;
        }
        for m in &mut self.mine {
            let Some(net) = m.net else { continue };
            let mine = riding == Some(m.car);
            let every = if mine { STATE_MS } else { STATE_STANDS_MS };
            if if m.street { street != Some(m.car) } else { now.saturating_sub(m.read_at) < every } {
                continue;
            }
            m.read_at = now;
            let me = Some(ped).filter(|_| mine && g.in_seat(m.car, DRIVER as i32) == Some(ped));
            let Some(mut c) = g.condition(m.car, m.told.open(), me) else { continue };
            if me.is_none() {
                c.dirt = m.told.dirt();
            }
            if let Some(c) = m.told.news(now, c) {
                out.push(Outgoing::NodeOf { net, node: NODE_CONDITION, data: c.encode() });
            }
        }
    }

    /// Another connection: what was claimed on the last is asked for again.
    pub(crate) fn renew(&mut self, now: u64, view: &View, out: &mut Vec<Outgoing>) {
        if self.session != view.session {
            self.session = view.session;
            self.seat = None;
            self.mine.retain(|m| !m.street);
            for m in &mut self.mine {
                (m.net, m.said, m.sent, m.asked_at) = (None, false, None, now);
                m.told = Told::default();
                self.next_local = self.next_local.wrapping_add(1).max(1);
                m.local = self.next_local;
                out.push(Outgoing::Claim { local: m.local, kind: ENTITY_VEHICLE });
            }
        }
    }

    /// What is mine and what is not, as the server says.
    fn claims(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], view: &View, out: &mut Vec<Outgoing>) {
        self.renew(now, view, out);
        for m in &mut self.mine {
            m.net = m.net.or_else(|| view.mine.get(&m.local).copied());
            if m.net.is_none() && now.saturating_sub(m.asked_at) >= CLAIM_AGAIN_MS {
                self.next_local = self.next_local.wrapping_add(1).max(1);
                (m.local, m.asked_at) = (self.next_local, now);
                out.push(Outgoing::Claim { local: m.local, kind: ENTITY_VEHICLE });
            }
            if let Some(net) = m.net.filter(|_| !std::mem::replace(&mut m.said, m.net.is_some())) {
                out.push(Outgoing::NodeOf { net, node: NODE_MODEL, data: m.model.encode() });
            }
        }
        // Someone else drives it now: what stands here is the copy of theirs.
        let mut given = Vec::new();
        let (copies, cars) = (&mut self.copies, &view.cars);
        self.mine.retain(|m| {
            let Some(net) = m.net.filter(|n| !view.owned.contains(n) && cars.iter().any(|c| c.net == *n)) else { return true };
            tracing::info!("online: vehicle {net} is driven by someone else now");
            copies.insert(net, Copy { car: Some(m.car), ready: true, painted: true, ..Copy::default() });
            given.push(m.car);
            false
        });
        for car in given {
            g.keep_vehicle(car, true);
            // Whoever of the street sat in it leaves it to them.
            for seat in -1..=g.seats(car) {
                if let Some(p) = g.in_seat(car, seat).filter(|&p| p != ped) {
                    g.get_out(p);
                }
            }
        }
        // And one of theirs is mine.
        let taken: Vec<u16> = self.copies.keys().copied().filter(|n| view.owned.contains(n)).collect();
        for net in taken {
            let Some(c) = self.copies.remove(&net) else { continue };
            self.orphans.extend(c.task);
            let Some((car, model)) = c.car.and_then(|car| Some((car, g.model_of(car)?))) else {
                out.push(Outgoing::Release { net });
                continue;
            };
            tracing::info!("online: vehicle {net} is the player's now");
            self.taken += 1;
            if c.kept_at.is_some() {
                g.only_driver(car, None);
            }
            g.keep_vehicle(car, false);
            g.free_lights(car);
            let model = Model { model, look: 0 };
            self.mine.push(Mine { car, local: 0, net: Some(net), asked_at: now, model, said: true, sent: None, used_at: now, street: false, told: Told::anew(), read_at: 0 });
        }
        // Answered too late, or from before a loading: nobody has it.
        for &net in view.owned.iter().filter(|n| !self.people.contains(n) && !self.mine.iter().any(|m| m.net == Some(**n))) {
            out.push(Outgoing::Release { net });
        }
        // Gone from this game, left far behind, or one too many.
        let own = || self.mine.iter().filter(|m| !m.street);
        let oldest = (own().count() > MINE_KEPT).then(|| own().map(|m| m.used_at).min()).flatten();
        self.mine.retain(|m| {
            let there = g.entity_exists(m.car);
            let far = there && g.coords(m.car).is_some_and(|p| apart(p, at) > LEFT_BEHIND_M);
            let extra = !m.street && Some(m.used_at) == oldest && m.used_at != now;
            // Not answered yet: the answer would find nobody.
            if (there && !far && !extra) || m.net.is_none() && there {
                return true;
            }
            out.extend(m.net.map(|net| Outgoing::Release { net }));
            if there && !m.street {
                g.let_go(m.car);
            }
            false
        });
    }

    /// The others' vehicles: made, driven, taken away.
    fn copies(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], riding: Option<Entity>, view: &View) {
        let orphans = &mut self.orphans;
        self.copies.retain(|net, c| {
            if view.cars.iter().any(|v| v.net == *net) {
                return true;
            }
            orphans.extend(c.task);
            if let Some(car) = c.car {
                if c.shown.horn {
                    g.change(car, Change::Horn(false));
                }
                // Not from under the player: it is then one like any other.
                if c.made && riding != Some(car) {
                    g.hide_vehicle(car, true);
                    self.bin.add(now, car);
                } else {
                    g.let_go(car);
                }
            }
            false
        });
        let mut started = false;
        for v in view.cars.iter().filter(|v| !view.owned.contains(&v.net)) {
            let (Some(model), Some(pose), Some(ahead)) = (v.model, v.pose, v.ahead) else { continue };
            let c = self.copies.entry(v.net).or_default();
            if let Some(ticket) = c.task {
                match g.poll_ped(ticket) {
                    PedTask::Waiting => continue,
                    PedTask::Refused => {
                        (c.task, c.next_try) = (None, now + RETRY_MS);
                        tracing::info!("online: vehicle {} was not made: again in {} s", v.net, RETRY_MS / 1000);
                    }
                    PedTask::Done(car) => {
                        g.keep_vehicle(car, true);
                        g.set_rotation(car, angles(&pose));
                        g.hide_vehicle(car, true);
                        (c.car, c.made, c.task, c.asked_at) = (Some(car), true, None, None);
                        (c.wheels, c.engine_at, c.shown) = Default::default();
                        (c.made_at, c.ready, c.painted) = (now, false, model.look == 0);
                        self.made += 1;
                        tracing::info!("online: vehicle {} made with model {:#018x}", v.net, model.model);
                    }
                }
            }
            if c.car.is_some_and(|car| !g.entity_exists(car)) {
                (c.car, c.next_try) = (None, now + 1_000);
            }
            let Some(car) = c.car else {
                if c.task.is_none() && c.next_try <= now && !started {
                    let since = *c.asked_at.get_or_insert(now);
                    if g.request_model(model.model) {
                        started = true;
                        c.task = g.start_vehicle(model.model, pose.pos, pose.heading);
                        if c.task.is_none() {
                            c.next_try = now + RETRY_MS;
                        }
                    } else if now.saturating_sub(since) >= MODEL_WAIT_MS {
                        (c.asked_at, c.next_try) = (None, now + 6 * RETRY_MS);
                        tracing::info!("online: vehicle {}: its model {:#018x} does not load", v.net, model.model);
                    }
                }
                continue;
            };
            if !c.ready {
                let old = now.saturating_sub(c.made_at);
                if old >= PAINT_MS && !std::mem::replace(&mut c.painted, true) {
                    g.apply_preset(car, model.look);
                }
                if old < NEW_MS {
                    continue;
                }
                c.ready = true;
                g.hide_vehicle(car, false);
                g.keep_vehicle(car, true);
            }
            let driven = view.driven.contains(&v.net);
            if let Some(want) = v.condition {
                if let Some(horn) = c.shown.horn(&want) {
                    g.change(car, horn);
                }
                if c.shown.due(now, &want)
                    && let Some(have) = g.condition(car, want.open, None)
                {
                    let todo = c.shown.step(now, &have, &want, riding == Some(car));
                    if !todo.is_empty() {
                        tracing::debug!("online: vehicle {}: {todo:?}", v.net);
                    }
                    for what in todo {
                        g.change(car, what);
                    }
                }
            }
            if driven && v.condition.is_none() && c.engine_at.is_none_or(|t| now.saturating_sub(t) >= ENGINE_EVERY_MS) {
                c.engine_at = Some(now);
                g.engine_on(car);
            }
            // The game's ways in go for the wheel: not for that of a player.
            if !view.rider(v.net, DRIVER) {
                if c.kept_at.take().is_some() {
                    g.only_driver(car, None);
                }
            } else if c.kept_at.is_none_or(|t| now.saturating_sub(t) >= KEEP_EVERY_MS)
                && let Some(driver) = g.in_seat(car, DRIVER as i32).filter(|d| *d != ped)
            {
                c.kept_at = Some(now);
                g.only_driver(car, Some(driver));
            }
            let (Some(pos), Some(rot)) = (g.coords(car), g.rotation(car)) else { continue };
            let body = Body { pos, rot, vel: g.velocity(car).unwrap_or_default(), on_wheels: g.on_wheels(car) };
            let push = c.wheels.step(&body, &pose, &ahead, apart(pos, at), riding == Some(car));
            if let Some(p) = push.place {
                g.set_coords_no_offset(car, p);
            }
            // The game drops the speed with the angles: the speed comes last.
            if let Some(r) = push.rot {
                g.set_rotation(car, r);
            }
            if let Some(s) = push.velocity {
                g.set_velocity(car, s);
            }
        }
    }

    /// Where the player sits, and where they are about to.
    #[allow(clippy::too_many_arguments)]
    fn sit(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], riding: Option<Entity>, view: &View, out: &mut Vec<Outgoing>) {
        let Some(car) = riding else {
            self.tell_seat(0, 0, out);
            self.sat = false;
            let pressed = g.pressed(ride::ENTER);
            if !self.ride.on_foot(g, now, ped, pressed) && !g.is_dead(ped) {
                self.beside(g, now, ped, at, pressed, view);
            }
            self.tell_way(g, ped, view, out);
            return;
        };
        self.way = None;
        // The start of getting out, a while before being out.
        let sits = g.sitting(ped);
        if std::mem::replace(&mut self.sat, sits) && !sits
            && let Some(net) = self.net_of(car)
        {
            out.push(Outgoing::Event { event: EVENT_LEAVE_VEHICLE, data: net.to_le_bytes().to_vec() });
        }
        let last = self.seat.map_or(DRIVER, |s| s.1) as i32;
        let seat = std::iter::once(last).chain(-1..=g.seats(car)).find(|&s| g.in_seat(car, s) == Some(ped));
        if let Some(net) = self.net_of(car) {
            self.ride.aboard(g, now, ped, (net, car), seat, view.rider(net, DRIVER));
            // Just put back from the wheel.
            if seat == Some(DRIVER as i32) && self.ride.seat().is_some() {
                return;
            }
        }
        // Between two seats, or getting out.
        let Some(seat) = seat.map(|s| s as i8) else { return };
        let known = self.mine.iter().any(|m| m.car == car) || self.copies.values().any(|c| c.car == Some(car));
        if !known {
            if seat == DRIVER
                && let Some(model) = g.model_of(car)
            {
                g.keep_vehicle(car, false);
                self.claim(g, now, car, model, false, out);
            }
            return;
        }
        let Some(net) = self.net_of(car) else { return };
        if let Some(m) = self.mine.iter_mut().find(|m| m.car == car) {
            m.used_at = now;
            if std::mem::take(&mut m.street) {
                g.keep_vehicle(car, false);
            }
        }
        if seat == DRIVER && view.rider(net, DRIVER) {
            // Two at one wheel: the one who was there keeps it.
            if self.boarded_at.is_none_or(|t| now.saturating_sub(t) >= BOARD_EVERY_MS)
                && !view.owned.contains(&net)
                && let Some(free) = free_seat(g, view, net, car)
            {
                self.boarded_at = Some(now);
                g.put_in_seat(ped, car, free);
            }
            return;
        }
        self.tell_seat(net, seat, out);
        if seat == DRIVER
            && !view.owned.contains(&net)
            && self.took_at.is_none_or(|t| now.saturating_sub(t) >= TAKE_EVERY_MS)
        {
            self.took_at = Some(now);
            out.push(Outgoing::Take { net });
        }
    }

    /// The way into a vehicle another player drives: a seat beside them, whatever the game does.
    fn beside(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], pressed: bool, view: &View) {
        let to = match g.boarding(ped) {
            // Going for a seat someone is in.
            Some((Some(car), seat)) => self.net_of(car).filter(|n| view.rider(*n, seat as i8)).map(|n| (n, car)),
            Some((None, _)) => self.driven_beside(g, at, view),
            None if pressed => self.driven_beside(g, at, view),
            None => None,
        };
        let Some((net, car)) = to else { return };
        match free_seat(g, view, net, car) {
            Some(seat) => self.ride.start(g, now, ped, (net, car), seat, true),
            None => {
                g.clear_tasks(ped);
                if self.boarded_at.is_none_or(|t| now.saturating_sub(t) >= BOARD_EVERY_MS) {
                    self.boarded_at = Some(now);
                    crate::shops::tell_player("Ce véhicule est complet.");
                }
            }
        }
    }

    /// The nearest vehicle in reach, if another player drives it.
    fn driven_beside(&self, g: &mut impl Game, at: [f32; 3], view: &View) -> Option<(u16, Entity)> {
        if !view.riders.iter().any(|r| r.2 == DRIVER) {
            return None;
        }
        let mut cars: Vec<Entity> = self.mine.iter().map(|m| m.car).chain(self.copies.values().filter_map(|c| c.car)).collect();
        let street = g.streets(at, ride::REACH_M).unwrap_or_default();
        cars.extend(street.iter().filter(|n| n.kind == Kind::Vehicle).map(|n| n.handle));
        let far = |g: &mut _, car| Game::coords(g, car).map(|p| apart(p, at)).filter(|d| *d <= ride::REACH_M);
        let near = cars.into_iter().filter_map(|car| Some((far(g, car)?, car))).min_by(|a, b| a.0.total_cmp(&b.0))?;
        self.net_of(near.1).filter(|n| view.rider(*n, DRIVER)).map(|n| (n, near.1))
    }

    /// The others see the player walk to the door and get in.
    fn tell_way(&mut self, g: &mut impl Game, ped: Entity, view: &View, out: &mut Vec<Outgoing>) {
        let to = self.ride.seat().or_else(|| g.boarding(ped).and_then(|(car, seat)| Some((car?, seat))));
        let to = to.and_then(|(car, seat)| Some((self.net_of(car)?, seat as i8))).filter(|t| !view.rider(t.0, t.1));
        if self.way != to {
            self.way = to;
            let (net, seat) = to.unwrap_or_default();
            out.push(Outgoing::Event { event: EVENT_ENTER_VEHICLE, data: seventh_proto::vehicle(net, seat) });
        }
    }

    fn tell_seat(&mut self, net: u16, seat: i8, out: &mut Vec<Outgoing>) {
        if self.seat != Some((net, seat)) {
            self.seat = Some((net, seat));
            out.push(Outgoing::Node { node: NODE_VEHICLE, data: seventh_proto::vehicle(net, seat) });
        }
    }

    /// Beside someone at once: the nearest vehicle with a player in it. False: there is none.
    pub fn hop_in(&mut self, g: &mut impl Game, ped: Entity, at: [f32; 3], view: &View) -> bool {
        let mut near: Vec<(f32, u16, Entity)> = Vec::new();
        for &(_, net, _) in &view.riders {
            if let Some(car) = self.handle(net)
                && let Some(p) = g.coords(car)
                && apart(p, at) <= HOP_IN_M
            {
                near.push((apart(p, at), net, car));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, net, car) in near {
            if let Some(seat) = free_seat(g, view, net, car) {
                g.put_in_seat(ped, car, seat);
                return true;
            }
        }
        false
    }

    /// The poses of mine.
    fn send(&mut self, g: &mut impl Game, now: u64, riding: Option<Entity>, out: &mut Vec<Outgoing>) {
        for m in &mut self.mine {
            let Some(net) = m.net else { continue };
            let since = m.sent.map_or(u64::MAX, |s| now.saturating_sub(s.1));
            let every = match () {
                _ if m.street => STREET_EVERY_MS,
                _ if self.close && riding == Some(m.car) => CLOSE_EVERY_MS,
                _ => MOVES_EVERY_MS,
            };
            if since < every {
                continue;
            }
            let (Some(pos), Some(rot)) = (g.coords(m.car), g.rotation(m.car)) else { continue };
            let vel = g.velocity(m.car).unwrap_or_default();
            let moved = riding == Some(m.car)
                || vel.iter().any(|v| v.abs() > 0.2)
                || m.sent.is_none_or(|(p, _)| p.pos.iter().zip(&pos).any(|(a, b)| (a - b).abs() > 0.05));
            if !moved && since < STANDS_EVERY_MS {
                continue;
            }
            let pose = Pose { pos, heading: rot[2].rem_euclid(std::f32::consts::TAU), vel, flags: 0, rot: [rot[0], rot[1]] };
            m.sent = Some((pose, now));
            out.push(Outgoing::MoveOf { net, pose });
        }
    }
}

/// The first seat beside the driver's with nobody in it, here or on the server.
fn free_seat(g: &mut impl Game, view: &View, net: u16, car: Entity) -> Option<i32> {
    (0..g.seats(car)).find(|&s| !view.rider(net, s as i8) && g.in_seat(car, s).is_none())
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn angles(p: &Pose) -> [f32; 3] {
    [p.rot[0], p.rot[1], p.heading]
}

/// A copy as the game has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub vel: [f32; 3],
    pub on_wheels: bool,
}

/// What to do with it this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub place: Option<[f32; 3]>,
    pub rot: Option<[f32; 3]>,
    pub velocity: Option<[f32; 3]>,
}

/// Farther off than this: put there.
const SNAP_M: f32 = 15.0;
const SNAP_UP_M: f32 = 3.0;
/// The part of what is missing made up for in a second, and the most.
const PULL: f32 = 3.0;
const PULL_MPS: f32 = 12.0;
/// Standing where it should, it is left alone: in under the first, out over the second.
const REST: (f32, f32) = (0.3, 0.6);
/// Placed every frame from here on, moved by its speed again from there.
const CARRY_M: (f32, f32) = (30.0, 25.0);
/// Angles this far off are written; a copy on its wheels keeps its own lean unless it differs more.
const ANGLE: f32 = 2.0 * std::f32::consts::PI / 180.0;
const LEAN: (f32, f32) = (0.07, 0.12);

#[derive(Clone, Copy, Debug, Default)]
pub struct Wheels {
    rests: bool,
    carried: bool,
    settled: bool,
}

impl Wheels {
    /// `pose`: a moment ago, smooth; `ahead`: now. `from_me`: metres to the player.
    pub fn step(&mut self, own: &Body, pose: &Pose, ahead: &Pose, from_me: f32, aboard: bool) -> Push {
        self.carried = !aboard && from_me > if self.carried { CARRY_M.1 } else { CARRY_M.0 };
        let to = if self.carried { pose } else { ahead };
        let d = [to.pos[0] - own.pos[0], to.pos[1] - own.pos[1], to.pos[2] - own.pos[2]];
        let flat = d[0].hypot(d[1]);
        let speed = to.vel.iter().map(|v| v * v).sum::<f32>().sqrt();
        let bound = if self.rests { REST.1 } else { REST.0 };
        self.rests = self.settled && speed < bound && flat < bound && d[2].abs() < 1.2;
        let off = |a: f32, b: f32| turn(a, b).abs();
        if self.rests {
            // Only its way round, and that seldom.
            let rot = (off(own.rot[2], to.heading) > 3.0 * ANGLE).then_some([own.rot[0], own.rot[1], to.heading]);
            return Push { rot, ..Push::default() };
        }
        if !self.settled || flat > SNAP_M || d[2].abs() > SNAP_UP_M || self.carried {
            self.settled = true;
            return Push { place: Some(to.pos), rot: Some(angles(to)), velocity: Some(to.vel) };
        }

        let k = PULL * (PULL_MPS / (flat * PULL).max(PULL_MPS));
        let mut v = [to.vel[0] + d[0] * k, to.vel[1] + d[1] * k, own.vel[2]];
        let flying = !own.on_wheels && (to.vel[2].abs() > 2.0 || d[2].abs() > 0.5);
        if flying {
            v[2] = to.vel[2] + (d[2] * PULL).clamp(-6.0, 6.0);
        } else if d[2] > 0.15 {
            v[2] += d[2].min(1.0);
        }

        let leans = off(own.rot[0], to.rot[0]) > LEAN.0 || off(own.rot[1], to.rot[1]) > LEAN.1 || !own.on_wheels;
        let tilt = if leans { to.rot } else { [own.rot[0], own.rot[1]] };
        let wrong = off(own.rot[2], to.heading).max(off(own.rot[0], tilt[0])).max(off(own.rot[1], tilt[1]));
        let rot = if aboard {
            // From inside every step shows: a part of the way each frame.
            let part = |a: f32, b: f32| a + turn(a, b) * 0.25;
            (wrong > 0.15 * ANGLE).then(|| [part(own.rot[0], tilt[0]), part(own.rot[1], tilt[1]), part(own.rot[2], to.heading)])
        } else {
            (wrong > ANGLE).then_some([tilt[0], tilt[1], to.heading])
        };
        Push { place: None, rot, velocity: Some(v) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const CAR: Entity = [77, 0];
    const BIN: u64 = 2000;
    const ME: Entity = [0x5EED, 1];

    fn pose(x: f32, vx: f32) -> Pose {
        Pose { pos: [x, 0.0, 10.0], vel: [vx, 0.0, 0.0], ..Pose::default() }
    }

    fn info(net: u16, x: f32) -> CarInfo {
        CarInfo { net, model: Some(Model { model: 5, look: 0 }), pose: Some(pose(x, 0.0)), ahead: Some(pose(x, 0.0)), condition: None }
    }

    fn world() -> (FakeGame, Cars) {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(5);
        g.add_vehicle(CAR, 5, [2.0, 0.0, 10.0]);
        (g, Cars::default())
    }

    fn step(c: &mut Cars, g: &mut FakeGame, now: u64, view: &View) -> Vec<Outgoing> {
        let mut out = Vec::new();
        c.update(g, now, ME, [0.0, 0.0, 10.0], view, &mut out);
        out
    }

    #[test]
    fn what_the_player_drives_is_claimed_said_and_followed() {
        let (mut g, mut c) = world();
        let mut view = View { session: 1, ..View::default() };
        assert_eq!(step(&mut c, &mut g, 0, &view), [Outgoing::Node { node: NODE_VEHICLE, data: vec![0, 0, 0] }], "on foot");
        g.seated.insert(ME, (CAR, -1));
        assert_eq!(step(&mut c, &mut g, 16, &view), [Outgoing::Claim { local: 1, kind: ENTITY_VEHICLE }]);
        assert!(step(&mut c, &mut g, 32, &view).is_empty(), "one claim, then the answer is waited for");
        view.mine.insert(1, 40);
        view.owned.insert(40);
        let out = step(&mut c, &mut g, 48, &view);
        assert!(out.contains(&Outgoing::NodeOf { net: 40, node: NODE_MODEL, data: Model { model: 5, look: 6 }.encode() }));
        assert!(out.contains(&Outgoing::Node { node: NODE_VEHICLE, data: seventh_proto::vehicle(40, -1) }));
        assert!(out.iter().any(|o| matches!(o, Outgoing::MoveOf { net: 40, .. })));
        assert_eq!(c.handle(40), Some(CAR));
        // Left standing: its place now and then, for the others to see it.
        g.seated.clear();
        let out: Vec<_> = (1..=20).flat_map(|i| step(&mut c, &mut g, 48 + i * 100, &view)).collect();
        assert_eq!(out.iter().filter(|o| matches!(o, Outgoing::MoveOf { .. })).count(), 2);
        // Another connection: claimed again.
        view = View { session: 2, ..View::default() };
        assert!(step(&mut c, &mut g, 3000, &view).contains(&Outgoing::Claim { local: 2, kind: ENTITY_VEHICLE }));
        view.mine.insert(2, 41);
        view.owned.insert(41);
        step(&mut c, &mut g, 3016, &view);
        // The game took it away.
        let mut left = Cars::default();
        step(&mut left, &mut g, 3024, &view);
        g.seated.insert(ME, (CAR, -1));
        step(&mut left, &mut g, 3024, &view);
        left.clear(&mut g);
        assert_eq!(g.let_go, [CAR], "out of the world: the game may have it");
        g.seated.clear();
        g.existing.remove(&CAR);
        assert_eq!(step(&mut c, &mut g, 3032, &view), [Outgoing::Release { net: 41 }]);
    }

    #[test]
    fn someone_elses_is_made_once_driven_and_taken_away_with_them() {
        let (mut g, mut c) = world();
        let mut view = View { session: 1, cars: vec![info(9, 5.0)], riders: vec![(3, 9, -1)], driven: [9].into(), ..View::default() };
        for i in 0..12 {
            step(&mut c, &mut g, i * 180, &view);
        }
        let car = c.handle(9).expect("made");
        assert_eq!((c.made, g.coords[&car]), (1, [5.0, 0.0, 10.0]));
        assert!(g.log.iter().any(|l| l.starts_with("engine")));
        // Pulled along when its pose goes on.
        view.cars[0].ahead = Some(pose(7.0, 10.0));
        step(&mut c, &mut g, 3000, &view);
        assert_eq!(g.velocities[&car], [16.0, 0.0, 0.0]);
        view.cars.clear();
        step(&mut c, &mut g, 3016, &view);
        assert!(g.hidden.contains(&(car, true)) && c.handle(9).is_none());
        c.sweep(&mut g, 3000 + BIN);
        assert!(!g.deleted.contains(&car), "not at once");
        c.sweep(&mut g, 3100 + BIN);
        assert!(g.deleted.contains(&car));
    }

    #[test]
    fn a_seat_someone_is_in_is_left_to_them() {
        let (mut g, mut c) = world();
        let view = View { session: 1, cars: vec![info(9, 5.0)], riders: vec![(3, 9, -1), (4, 9, 0)], ..View::default() };
        for i in 0..12 {
            step(&mut c, &mut g, i * 180, &view);
        }
        let car = c.handle(9).unwrap();
        g.add_vehicle([1, 1], 7, [9.0, 9.0, 10.0]);
        g.seated.insert([3, 3], (car, -1));
        step(&mut c, &mut g, 2900, &view);
        assert_eq!(g.only[&car], [3, 3], "the wheel is its driver's alone");
        // The game heads for the wheel, of what it does not say yet: beside instead.
        g.getting_in = Some((None, -1));
        let out = step(&mut c, &mut g, 3000, &view);
        assert!(g.log.contains(&format!("get in {ME:?} {car:?} 1")), "{:?}", g.log);
        assert_eq!(out, [Outgoing::Event { event: EVENT_ENTER_VEHICLE, data: seventh_proto::vehicle(9, 1) }]);
        // It pulls the driver out all the same: into the seat at once.
        g.pulling = true;
        step(&mut c, &mut g, 3016, &view);
        assert_eq!(g.seated[&ME], (car, 1));
        g.pulling = false;
        g.getting_in = None;
        step(&mut c, &mut g, 3032, &view);
        // Moved over to the wheel: back.
        g.seated.remove(&[3, 3]);
        g.seated.insert(ME, (car, -1));
        let out = step(&mut c, &mut g, 3048, &view);
        assert_eq!(g.seated[&ME], (car, 1));
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Take { .. })));
        // Out by the button, the others told as it begins.
        g.buttons = vec![ride::EXIT];
        step(&mut c, &mut g, 3064, &view);
        g.buttons.clear();
        assert_eq!(g.log.last().unwrap(), "leave 0");
        g.rising = true;
        let out = step(&mut c, &mut g, 3080, &view);
        assert_eq!(out, [Outgoing::Event { event: EVENT_LEAVE_VEHICLE, data: vec![9, 0] }]);
        g.rising = false;
        g.seated.clear();
        step(&mut c, &mut g, 3096, &view);
        // By the button, but another vehicle is nearer: the game's own way.
        g.buttons = vec![ride::ENTER];
        g.add_vehicle(CAR, 5, [2.0, 0.0, 10.0]);
        g.street = vec![Near { handle: CAR, ..crate::street::tests::a_car() }];
        let n = g.log.len();
        step(&mut c, &mut g, 3112, &view);
        assert_eq!(g.log.len(), n);
        g.street.clear();
        step(&mut c, &mut g, 3128, &view);
        assert_eq!(g.log.last().unwrap(), &format!("get in {ME:?} {car:?} 1"));
        // Some bodies cannot climb in.
        g.buttons.clear();
        step(&mut c, &mut g, 3128 + 5000, &view);
        assert_eq!(g.seated[&ME], (car, 1));
        g.seated.clear();
        (c.ride, c.seat) = Default::default();
        // At the wheel all the same.
        g.seated.insert(ME, (car, -1));
        let out = step(&mut c, &mut g, 9000, &view);
        assert_eq!(g.seated[&ME], (car, 1));
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Take { .. })));
        assert_eq!(step(&mut c, &mut g, 9016, &view), [Outgoing::Node { node: NODE_VEHICLE, data: seventh_proto::vehicle(9, 1) }]);
        // By the command, from beside it.
        g.seated.clear();
        assert!(c.hop_in(&mut g, ME, [4.0, 0.0, 10.0], &view));
        assert_eq!(g.seated[&ME], (car, 1));
        assert!(!c.hop_in(&mut g, ME, [40.0, 0.0, 10.0], &view));
    }

    #[test]
    fn the_state_it_is_in_is_told_and_put_on_the_copy() {
        use seventh_proto::condition::{C_ENGINE, C_HORN};
        let (mut g, mut c) = world();
        let mut view = View { session: 1, ..View::default() };
        g.seated.insert(ME, (CAR, -1));
        step(&mut c, &mut g, 1000, &view);
        view.mine.insert(1, 40);
        view.owned.insert(40);
        let told = |out: Vec<Outgoing>| {
            let of = |o| match o {
                Outgoing::NodeOf { net: 40, node: NODE_CONDITION, data } => Condition::decode(&data),
                _ => None,
            };
            out.into_iter().filter_map(of).collect::<Vec<_>>()
        };
        assert!(told(step(&mut c, &mut g, 1016, &view)).is_empty(), "whole and still, as a copy is made");
        let hit = Condition { tyres: 1, body: 90, flags: C_HORN | C_ENGINE, ..Condition::default() };
        g.conditions.insert(CAR, hit);
        assert_eq!(told(step(&mut c, &mut g, 1200, &view)), [hit]);
        assert!(told(step(&mut c, &mut g, 1400, &view)).is_empty());
        // On the other screen.
        let (mut g, mut c) = world();
        let view = View { session: 1, cars: vec![CarInfo { condition: Some(hit), ..info(9, 5.0) }], driven: [9].into(), ..View::default() };
        step(&mut c, &mut g, 0, &view);
        step(&mut c, &mut g, 16, &view);
        assert!(g.changed.is_empty(), "not while it is made");
        step(&mut c, &mut g, 1800, &view);
        assert_eq!(g.changed, [Change::Horn(true), Change::Body(90), Change::Tyre(0), Change::Engine(true)]);
        g.conditions.insert(c.handle(9).unwrap(), hit);
        step(&mut c, &mut g, 4000, &view);
        assert_eq!(g.changed.len(), 4);
        // It goes while it sounds.
        step(&mut c, &mut g, 4016, &View { session: 1, ..View::default() });
        assert_eq!(g.changed.last(), Some(&Change::Horn(false)));
    }

    #[test]
    fn whoever_drives_it_has_it() {
        let (mut g, mut c) = world();
        let mut view = View { session: 1, cars: vec![info(9, 5.0)], ..View::default() };
        for i in 0..12 {
            step(&mut c, &mut g, i * 180, &view);
        }
        let car = c.handle(9).unwrap();
        g.seated.insert(ME, (car, -1));
        assert!(step(&mut c, &mut g, 3000, &view).contains(&Outgoing::Take { net: 9 }));
        assert!(!step(&mut c, &mut g, 3016, &view).contains(&Outgoing::Take { net: 9 }), "not every frame");
        view.cars.clear();
        view.owned.insert(9);
        let out = step(&mut c, &mut g, 3032, &view);
        assert!(out.iter().any(|o| matches!(o, Outgoing::MoveOf { net: 9, .. })), "{out:?}");
        assert_eq!(c.handle(9), Some(car));
        // Then another player takes it back: the same vehicle here.
        g.seated.clear();
        view.owned.clear();
        view.cars.push(info(9, 5.0));
        step(&mut c, &mut g, 3048, &view);
        assert_eq!(c.handle(9), Some(car));
        assert_eq!(c.made, 1);
    }

    #[test]
    fn a_copy_keeps_up_with_its_driver_and_rests_with_it() {
        // A car whose springs and wheels do what its speed says.
        let (mut own, mut w) = (Body { pos: [0.0, 0.0, 10.0], on_wheels: true, ..Body::default() }, Wheels::default());
        let dt = 0.03;
        let mut places = 0;
        for i in 0..400 {
            let t = i as f32 * dt;
            let v = if t < 8.0 { 20.0 } else { 0.0 };
            let p = pose(t.min(8.0) * 20.0, v);
            let a = w.step(&own, &p, &p, 10.0, false);
            places += a.place.is_some() as u32;
            own.pos = a.place.unwrap_or(own.pos);
            own.vel = a.velocity.unwrap_or(own.vel);
            if w.rests {
                own.vel = [0.0; 3];
            }
            own.rot = a.rot.unwrap_or(own.rot);
            own.pos[0] += own.vel[0] * dt;
            if t > 1.0 {
                assert!((own.pos[0] - p.pos[0]).abs() < 1.2, "{t}: {} for {}", own.pos[0], p.pos[0]);
            }
        }
        assert_eq!(places, 1, "put there once, then driven");
        assert!(w.rests);
        // Far from the player it is placed; far off its pose too.
        assert!(w.step(&own, &pose(170.0, 9.0), &pose(170.0, 9.0), 60.0, false).place.is_some());
        assert!(w.step(&own, &pose(300.0, 9.0), &pose(300.0, 9.0), 10.0, false).place.is_some());
    }

    #[test]
    fn it_leans_on_its_own_springs_unless_the_driver_is_on_a_slope() {
        let mut w = Wheels { settled: true, ..Wheels::default() };
        let own = Body { pos: [0.0, 0.0, 10.0], rot: [0.01, 0.02, 0.0], on_wheels: true, ..Body::default() };
        let mut p = pose(0.0, 10.0);
        assert_eq!(w.step(&own, &p, &p, 5.0, false).rot, None);
        p.heading = 0.3;
        assert_eq!(w.step(&own, &p, &p, 5.0, false).rot, Some([0.01, 0.02, 0.3]));
        p.rot = [0.4, 0.0];
        assert_eq!(w.step(&own, &p, &p, 5.0, false).rot, Some([0.4, 0.0, 0.3]));
        // From inside, bit by bit.
        let r = w.step(&own, &p, &p, 0.0, true).rot.unwrap();
        assert!(r[2] > 0.05 && r[2] < 0.1, "{r:?}");
    }
}
