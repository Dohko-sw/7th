//! Vehicles everyone sees. The one the player drives is claimed from the server and its poses sent;
//! the others' are made here and driven after theirs; the riders of all of them are put in their
//! seats ([`crate::remotes`]). Who sits down at the wheel of someone else's vehicle takes it over.
//!
//! A copy near the player is moved by its speed, so that its wheels turn and its springs work: the
//! speed of the pose and a pull toward it, its own up and down while it stands on its wheels; its
//! angles are written only when they are off. The game does not move a copy farther than about
//! 30 m that way: those are placed. Rules and numbers from VI:MP's `client/vimp.cpp`
//! (`driveVehicle`) and `client/passenger.h`, and sixm's `ride.rs` (FasterMP), GPL-3.0-or-later.
//! It is driven with its driver's wheel and pedals ([`crate::pedals`]), which come with the pose: the
//! game leaves the handbrake pulled in a vehicle nobody of its own drives. A copy that rolls is
//! turned by how fast it spins, not by writing where it points, which presses its tyres into the
//! road (FasterMP's `puppets.rs`, GPL-3.0-or-later).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

use seventh_proto::{ENTITY_VEHICLE, EVENT_ENTER_VEHICLE, EVENT_LEAVE_VEHICLE, Model, NODE_MODEL, NODE_VEHICLE, Drive, Pose, turn};

use crate::condition::{Change, Shown, Told};
use crate::crowd::{Kind, Near};
use seventh_proto::{NODE_CONDITION, NODE_PAINT};
use seventh_proto::condition::{C_ENGINE, C_WRECK, Condition};
use crate::engine::PedTask;
use crate::guest::Guest;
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
/// How often a vehicle's colours are looked at, and how often a copy is asked to have them.
const LOOK_EVERY_MS: u64 = 1_000;
const LOOK_TRIES: u8 = 5;

/// The pedals of the players' copies nearer than this are pressed. Those of the street's, many, only
/// while they roll by themselves: standing or placed, the handbrake of their idle driver does.
const PEDALS_M: f32 = 120.0;
/// The first word in the log on how a copy rolls, and the next ones.
const ROLLS_MS: u64 = 5_000;
const ROLLS_AGAIN_MS: u64 = 60_000;
const ROLLS_MPS: f32 = 3.0;

/// Someone else's vehicle, as the server has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarInfo {
    pub net: u16,
    pub model: Option<Model>,
    /// Where it was a moment ago, between two known poses.
    pub pose: Option<Pose>,
    /// Where it is now, as far as its last speed and its bend say.
    pub ahead: Option<Pose>,
    pub condition: Option<Condition>,
    /// What it was painted since it was made.
    pub paint: Option<[u32; 2]>,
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
    /// Whose each vehicle of the others is.
    pub owners: BTreeMap<u16, u16>,
    /// The trailers the others' trucks pull ([`crate::tow`]).
    pub tows: BTreeMap<u16, u16>,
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
    paint: [u32; 2],
    look_at: u64,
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
    colours: Colours,
    shown: Shown,
    pressed: bool,
}

/// The variant and the paints a copy was last asked to have, until it has them.
#[derive(Debug, Default)]
struct Colours {
    look: u32,
    paint: [u32; 2],
    tries: u8,
    at: u64,
}

impl Colours {
    /// `empty`: nobody sits in it, for another variant is put on as a whole.
    fn step(&mut self, g: &mut impl Game, now: u64, net: u16, car: Entity, look: u32, paint: [u32; 2], empty: bool) {
        if (self.look, self.paint) != (look, paint) {
            *self = Colours { look, paint, ..Colours::default() };
        }
        if self.tries >= LOOK_TRIES || now < self.at {
            return;
        }
        self.at = now + LOOK_EVERY_MS;
        if look != 0 && g.preset(car) != Some(look) {
            if empty {
                self.tries += 1;
                g.apply_preset(car, look);
                if self.tries == LOOK_TRIES {
                    tracing::info!("online: vehicle {net} does not take its colours {look:#010x}: the game has {:x?}", g.preset(car));
                }
            }
        } else if paint != [0; 2] && g.paint(car) != Some(paint) {
            self.tries += 1;
            g.apply_paint(car, paint);
        }
    }
}

#[derive(Debug, Default)]
pub struct Cars {
    /// Another player is close: the one ridden in is sent more often.
    pub close: bool,
    /// Those that stand in a garage: each game has its own, and none is shared ([`crate::homes`]).
    pub shut: BTreeSet<Entity>,
    /// The trailer behind the truck the player drives: it goes with it, pose for pose.
    pub(crate) tows: Option<Entity>,
    /// A trailer asked for, to go behind it.
    wanted: Option<u16>,
    /// Those of a delivery: none of them is one too many, and left behind they go
    /// ([`crate::haul`]).
    pub(crate) keeps: BTreeSet<Entity>,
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
    guest: Guest,
    /// When the log is next to say how a copy rolls.
    rolls_at: Option<u64>,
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
    pub(crate) fn with_copy(net: u16, car: Entity) -> Cars {
        Cars { copies: [(net, Copy { car: Some(car), ready: true, ..Copy::default() })].into(), ..Cars::default() }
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

    #[cfg(test)]
    pub(crate) fn sits_for_test(&mut self, net: u16, seat: i8) {
        self.seat = Some((net, seat));
    }

    /// Where the player sits, as the others were told.
    pub fn seat(&self) -> Option<(u16, i8)> {
        self.seat
    }

    /// This street's own by its network id.
    pub(crate) fn of_street(&self, net: u16) -> Option<Entity> {
        self.mine.iter().find(|m| m.street && m.net == Some(net)).map(|m| m.car)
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

    /// One the player did not get in: a trailer, or a truck made for them.
    pub(crate) fn own(&mut self, g: &mut impl Game, now: u64, car: Entity, out: &mut Vec<Outgoing>) {
        if let Some(model) = g.model_of(car).filter(|_| self.net_of(car).is_none() && !self.is_mine(car)) {
            g.keep_vehicle(car, false);
            self.claim(g, now, car, model, false, out);
        }
    }

    /// Someone else's trailer, for the truck the player drives.
    pub(crate) fn take_over(&mut self, net: u16, out: &mut Vec<Outgoing>) {
        self.wanted = Some(net);
        out.push(Outgoing::Take { net });
    }

    pub(crate) fn is_mine(&self, car: Entity) -> bool {
        self.mine.iter().any(|m| m.car == car && !m.street)
    }

    /// Every vehicle the server knows of that is here, with its number.
    pub(crate) fn all(&self) -> Vec<(Option<u16>, Entity)> {
        let mine = self.mine.iter().filter(|m| !m.street).map(|m| (m.net, m.car));
        mine.chain(self.copies.iter().filter(|c| c.1.ready).filter_map(|(net, c)| Some((Some(*net), c.car?)))).collect()
    }

    fn claim(&mut self, g: &mut impl Game, now: u64, car: Entity, model: u64, street: bool, out: &mut Vec<Outgoing>) {
        self.next_local = self.next_local.wrapping_add(1).max(1);
        let local = self.next_local;
        out.push(Outgoing::Claim { local, kind: ENTITY_VEHICLE });
        let model = Model { model, look: g.preset(car).unwrap_or(0) };
        self.mine.push(Mine { car, local, net: None, asked_at: now, model, said: false, sent: None, used_at: now, street, told: Told::default(), read_at: 0, paint: [0; 2], look_at: 0 });
    }

    /// It stands on a parking place now ([`crate::homes`]): no longer the player's to share.
    pub(crate) fn give_up(&mut self, car: Entity, out: &mut Vec<Outgoing>) {
        self.mine.retain(|m| {
            if m.car == car {
                // Not answered yet: the answer finds nobody, and is given back then.
                out.extend(m.net.map(|net| Outgoing::Release { net }));
            }
            m.car != car
        });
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
        let ped = g.player_ped();
        for m in std::mem::take(&mut self.mine) {
            let sat_in = ped.is_some_and(|p| g.vehicle_of(p) == Some(m.car));
            if self.keeps.contains(&m.car) && !sat_in && g.entity_exists(m.car) {
                // It is made again when it is known who has it.
                g.delete_vehicle(m.car);
            } else if !m.street && g.entity_exists(m.car) {
                g.let_go(m.car);
            }
        }
        self.seat = None;
        self.guest.clear(g);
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
        self.carry(g, now, ped, at, riding, view);
        self.send(g, now, riding, out);
        self.tell_states(g, now, ped, riding, out);
    }

    /// The player beside someone, and how it goes, for the log.
    fn carry(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], riding: Option<Entity>, view: &View) {
        let theirs: Vec<Entity> = self.copies.values().filter(|c| c.ready).filter_map(|c| c.car).collect();
        // Thrown out all the same, and about to be put back: still kept from harm.
        let of = riding.or_else(|| self.ride.thrown_from());
        let of = of.filter(|&car| theirs.contains(&car) && g.in_seat(car, DRIVER as i32) != Some(ped));
        self.guest.step(g, now, ped, at, of, &theirs);

        let since = *self.rolls_at.get_or_insert(now + ROLLS_MS);
        if now < since {
            return;
        }
        let goes = |c: &Copy| c.pressed && c.wheels.speed > ROLLS_MPS;
        let aboard = |c: &Copy| c.car.is_some() && c.car == of;
        let Some((net, c)) = self.copies.iter().filter(|c| goes(c.1)).min_by_key(|c| (!aboard(c.1), !view.rider(*c.0, DRIVER))) else { return };
        let Some(car) = c.car else { return };
        self.rolls_at = Some(now + ROLLS_AGAIN_MS);
        let info = view.cars.iter().find(|v| v.net == *net);
        let told = info.and_then(|v| v.ahead).and_then(|p| p.drive).map(|d| d.parts());
        let runs = g.running(car);
        let body = (g.condition(car, 0, None).map(|h| h.body), info.and_then(|v| v.condition).map_or(seventh_proto::condition::WHOLE, |w| w.body));
        tracing::info!(
            "online: vehicle {net} ({}) goes at {:.1} m/s, its wheels at {:.1?} rad/s; steering, throttle, brake, handbrake {:.2?} for {:.2?} told; {} knocks of this game's refused, body {:?} of {}",
            if aboard(c) { "the player in it" } else if view.rider(*net, DRIVER) { "a player's" } else { "the street's" },
            c.wheels.speed,
            runs.and_then(|r| r.wheels),
            runs.map(|r| r.drive.parts()),
            told,
            c.wheels.knocks,
            body.0,
            body.1,
        );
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
            // Known a while after it was made, and another once it was repainted.
            if m.said && now.saturating_sub(m.look_at) >= LOOK_EVERY_MS {
                m.look_at = now;
                if let Some(look) = g.preset(m.car).filter(|l| *l != m.model.look) {
                    m.model.look = look;
                    out.push(Outgoing::NodeOf { net, node: NODE_MODEL, data: m.model.encode() });
                }
                if let Some(paint) = g.paint(m.car).filter(|p| *p != m.paint) {
                    m.paint = paint;
                    out.push(Outgoing::NodeOf { net, node: NODE_PAINT, data: seventh_proto::paint(paint) });
                }
            }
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
                (m.paint, m.look_at) = Default::default();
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
        let (mut given, mut away) = (Vec::new(), Vec::new());
        let (copies, cars) = (&mut self.copies, &view.cars);
        self.mine.retain(|m| {
            let Some(net) = m.net.filter(|n| !view.owned.contains(n) && cars.iter().any(|c| c.net == *n)) else { return true };
            if m.street && !view.rider(net, DRIVER) {
                // Given to a player it is nearer to: far from here, the copy of theirs is made anew.
                away.push(m.car);
                return false;
            }
            tracing::info!("online: vehicle {net} is driven by someone else now");
            copies.insert(net, Copy { car: Some(m.car), ready: true, painted: true, ..Copy::default() });
            given.push(m.car);
            false
        });
        for car in away {
            g.hide_vehicle(car, true);
            self.bin.add(now, car);
        }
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
            // Not at its wheel: one of the street, given to this game.
            let wanted = self.wanted.take_if(|w| *w == net).is_some();
            let street = g.vehicle_of(ped) != Some(car) && !wanted;
            if street && !c.ready {
                self.bin.add(now, car);
                out.push(Outgoing::Release { net });
                continue;
            }
            if !street {
                tracing::info!("online: vehicle {net} is the player's now");
                self.taken += 1;
            }
            if c.kept_at.is_some() {
                g.only_driver(car, None);
            }
            g.keep_vehicle(car, false);
            g.free_lights(car);
            if street {
                g.let_go(car);
            }
            let model = Model { model, look: g.preset(car).unwrap_or(0) };
            self.mine.push(Mine { car, local: 0, net: Some(net), asked_at: now, model, said: true, sent: None, used_at: now, street, told: Told::anew(), read_at: 0, paint: [0; 2], look_at: 0 });
        }
        // Answered too late, or from before a loading: nobody has it.
        for &net in view.owned.iter().filter(|n| !self.people.contains(n) && !self.mine.iter().any(|m| m.net == Some(**n))) {
            out.push(Outgoing::Release { net });
        }
        // Gone from this game, left far behind, or one too many.
        let own = || self.mine.iter().filter(|m| !m.street && !self.keeps.contains(&m.car));
        let oldest = (own().count() > MINE_KEPT).then(|| own().map(|m| m.used_at).min()).flatten();
        self.mine.retain(|m| {
            let there = g.entity_exists(m.car);
            let far = there && g.coords(m.car).is_some_and(|p| apart(p, at) > LEFT_BEHIND_M);
            let kept = self.keeps.contains(&m.car) || self.tows == Some(m.car);
            let extra = !m.street && !kept && Some(m.used_at) == oldest && m.used_at != now;
            // Not answered yet: the answer would find nobody.
            if (there && !far && !extra) || m.net.is_none() && there {
                return true;
            }
            out.extend(m.net.map(|net| Outgoing::Release { net }));
            if there && kept {
                // Made again where it stood, for whoever comes there.
                g.hide_vehicle(m.car, true);
                self.bin.add(now, m.car);
            } else if there && !m.street {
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
            if c.made {
                let empty = riding != Some(car) && !view.riders.iter().any(|r| r.1 == v.net);
                c.colours.step(g, now, v.net, car, model.look, v.paint.unwrap_or_default(), empty);
            }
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
                        // Its owner's word: whoever is in it goes with it.
                        if matches!(what, Change::Blow { .. }) && riding == Some(car) {
                            g.keep_seated(ped, false);
                        }
                        g.change(car, what);
                    }
                }
            }
            let aboard = riding == Some(car);
            // From inside the state does not start it: the game's own way in would fight that.
            let runs = v.condition.is_none_or(|w| aboard && w.is(C_ENGINE));
            if driven && runs && c.engine_at.is_none_or(|t| now.saturating_sub(t) >= ENGINE_EVERY_MS) {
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
            let push = c.wheels.step(now, &body, &pose, &ahead, apart(pos, at), aboard);
            // At the wheel of it, about to have it: the pedals are the player's.
            let mine = aboard && g.in_seat(car, DRIVER as i32) == Some(ped);
            let near = if aboard || view.rider(v.net, DRIVER) {
                !mine && apart(pos, at) < PEDALS_M && (driven || c.wheels.speed > REST.1)
            } else {
                !c.wheels.rests && !c.wheels.carried
            };
            let drive = if aboard { pose.drive } else { ahead.drive }.filter(|_| near).map(|d| c.wheels.feet(d));
            if drive.is_some() || c.pressed {
                c.pressed = drive.is_some();
                g.press(car, drive);
            }
            if let Some(p) = push.place {
                g.set_coords_no_offset(car, p);
            }
            // The game drops the speed with the angles: the speed comes last.
            if let Some(r) = push.rot {
                g.set_rotation(car, r);
            }
            if let Some(w) = push.spin
                && !g.spin(car, w)
                && turn(rot[2], ahead.heading).abs() > ANGLE
            {
                g.set_rotation(car, [rot[0], rot[1], ahead.heading]);
            }
            if let Some(s) = push.velocity {
                g.set_velocity(car, s);
            }
            if let Some(s) = push.wake {
                g.wake(car, s);
            }
        }
    }

    /// Where the player sits, and where they are about to.
    #[allow(clippy::too_many_arguments)]
    fn sit(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], riding: Option<Entity>, view: &View, out: &mut Vec<Outgoing>) {
        let Some(car) = riding else {
            let whole = |net: u16| view.cars.iter().any(|v| v.net == net && !v.condition.is_some_and(|c| c.is(C_WRECK)));
            if self.ride.thrown(g, now, ped, whole) {
                self.sat = false;
                return;
            }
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
            if self.shut.contains(&car) {
                return;
            }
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
        // What is pulled goes out with what pulls it, or the one would lag behind the other.
        let pulls = riding.is_some_and(|car| {
            let every = if self.close { CLOSE_EVERY_MS } else { MOVES_EVERY_MS };
            self.mine.iter().any(|m| m.car == car && m.net.is_some() && m.sent.is_none_or(|s| now.saturating_sub(s.1) >= every))
        });
        for m in &mut self.mine {
            let Some(net) = m.net else { continue };
            let since = m.sent.map_or(u64::MAX, |s| now.saturating_sub(s.1));
            let pulled = self.tows == Some(m.car) && riding.is_some();
            if pulled && !pulls {
                continue;
            }
            let every = match () {
                _ if pulled => 0,
                _ if m.street => STREET_EVERY_MS,
                _ if self.close && riding == Some(m.car) => CLOSE_EVERY_MS,
                _ => MOVES_EVERY_MS,
            };
            if since < every {
                continue;
            }
            let (Some(pos), Some(rot)) = (g.coords(m.car), g.rotation(m.car)) else { continue };
            let vel = g.velocity(m.car).unwrap_or_default();
            let moved = pulled
                || riding == Some(m.car)
                || vel.iter().any(|v| v.abs() > 0.2)
                || m.sent.is_none_or(|(p, _)| p.pos.iter().zip(&pos).any(|(a, b)| (a - b).abs() > 0.05));
            if !moved && since < STANDS_EVERY_MS {
                continue;
            }
            let pose = Pose { pos, heading: rot[2].rem_euclid(std::f32::consts::TAU), vel, flags: 0, rot: [rot[0], rot[1]], drive: g.pedals(m.car) };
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
    /// How fast it turns, in place of its angles.
    pub spin: Option<f32>,
    pub velocity: Option<[f32; 3]>,
    /// It sleeps: rolled forward this fast.
    pub wake: Option<f32>,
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
/// One that is placed does not turn its wheels: not where that is seen.
const CARRY_M: (f32, f32) = (60.0, 50.0);
/// Angles this far off are written; a copy on its wheels keeps its own lean unless it differs more.
const ANGLE: f32 = 2.0 * std::f32::consts::PI / 180.0;
const LEAN: (f32, f32) = (0.07, 0.12);
/// On its wheels and faster than this, it is turned by its spin while it points no farther off than
/// this: for the player in it, and for the others.
const TURNS_MPS: f32 = 1.0;
const TURNS: (f32, f32) = (0.5, 0.2);
/// What it points off by is made up for this fast (1/s), at most by this much, and the most in all.
const TURN_PULL: f32 = 4.0;
const TURN_PULL_MOST: f32 = 1.5;
const TURN_MOST: (f32, f32) = (2.5, 4.0);
/// Its driver's turn is measured over no less than this.
const TURN_OVER_MS: u64 = 50;
/// The angles as seen from inside: the part made up for in a second.
const INSIDE: f32 = 15.0;
/// A speed lost between two frames is a knock from here on; one upward is not let throw it.
const KNOCK_MPS: f32 = 3.0;
const HOP_MPS: f32 = 1.5;
/// Told to go, it stands: rolled forward after so many frames, and again.
const ASLEEP: u32 = 4;
const WAKE_EVERY_MS: u64 = 250;

#[derive(Clone, Copy, Debug, Default)]
pub struct Wheels {
    rests: bool,
    carried: bool,
    settled: bool,
    at: Option<u64>,
    /// From 0, where its driver is now, to 1, where they were a moment ago: smooth, for the player
    /// in it.
    inside: f32,
    /// Its driver's heading, when, and how fast it turned.
    turned: Option<(f32, u64, f32)>,
    wrote: Option<[f32; 3]>,
    asleep: u32,
    woken_at: Option<u64>,
    /// Its driver's speed.
    pub speed: f32,
    pub knocks: u32,
}

impl Wheels {
    /// `pose`: a moment ago, smooth; `ahead`: now. `from_me`: metres to the player.
    pub fn step(&mut self, now: u64, own: &Body, pose: &Pose, ahead: &Pose, from_me: f32, aboard: bool) -> Push {
        let dt = self.at.map_or(0.016, |t| now.saturating_sub(t).clamp(1, 100) as f32 / 1000.0);
        self.at = Some(now);
        self.carried = !aboard && from_me > if self.carried { CARRY_M.1 } else { CARRY_M.0 };
        self.inside = (self.inside + if aboard { dt } else { -dt }).clamp(0.0, 1.0);
        // The smooth line is a moment late, metres of it at speed: one goes over to it little by little,
        // or a car that comes nearer would jump there.
        let late = ((from_me - CARRY_M.0) / CARRY_M.0).clamp(0.0, 1.0);
        let to = &between(ahead, pose, if self.carried { late } else { self.inside });
        let rate = self.rate(now, pose.heading);
        let wrote = self.wrote.take();
        let d = [to.pos[0] - own.pos[0], to.pos[1] - own.pos[1], to.pos[2] - own.pos[2]];
        let flat = d[0].hypot(d[1]);
        let speed = to.vel.iter().map(|v| v * v).sum::<f32>().sqrt();
        self.speed = speed;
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
            return Push { place: Some(to.pos), rot: Some(angles(to)), velocity: Some(to.vel), ..Push::default() };
        }

        let k = PULL * (PULL_MPS / (flat * PULL).max(PULL_MPS));
        let mut v = [to.vel[0] + d[0] * k, to.vel[1] + d[1] * k, own.vel[2]];
        let flying = !own.on_wheels && (to.vel[2].abs() > 2.0 || d[2].abs() > 0.5);
        if flying {
            v[2] = to.vel[2] + (d[2] * PULL).clamp(-6.0, 6.0);
        } else if d[2] > 0.15 {
            v[2] += d[2].min(1.0);
        } else if d[2] < -0.06 && own.vel[2] > to.vel[2] + HOP_MPS {
            // Something here threw it up: its driver's stays on the road.
            v[2] = to.vel[2];
        }
        self.wrote = Some(v);
        // One that sleeps reads as still: that is no knock.
        let lost = |w: [f32; 3]| (w[0] - own.vel[0]).hypot(w[1] - own.vel[1]) > KNOCK_MPS && own.vel[0].hypot(own.vel[1]) > REST.0;
        self.knocks += wrote.is_some_and(lost) as u32;

        let leans = off(own.rot[0], to.rot[0]) > LEAN.0 || off(own.rot[1], to.rot[1]) > LEAN.1 || !own.on_wheels;
        let tilt = if leans { to.rot } else { [own.rot[0], own.rot[1]] };
        let wrong = off(own.rot[2], to.heading).max(off(own.rot[0], tilt[0])).max(off(own.rot[1], tilt[1]));
        let most = if aboard { TURNS.0 } else { TURNS.1 };
        let away = turn(own.rot[2], to.heading);
        let rolls = own.on_wheels && !leans && to.vel[0].hypot(to.vel[1]) > TURNS_MPS && away.abs() < most;
        let spin = rolls.then(|| {
            let most = if aboard { TURN_MOST.0 } else { TURN_MOST.1 };
            (rate + (away * TURN_PULL).clamp(-TURN_PULL_MOST, TURN_PULL_MOST)).clamp(-most, most)
        });
        let rot = if rolls {
            None
        } else if aboard {
            // From inside every step shows: a part of the way each frame.
            let near = 1.0 - (-INSIDE * dt).exp();
            let part = |a: f32, b: f32| a + turn(a, b) * near;
            (wrong > 0.15 * ANGLE).then(|| [part(own.rot[0], tilt[0]), part(own.rot[1], tilt[1]), part(own.rot[2], to.heading)])
        } else {
            (wrong > ANGLE).then_some([tilt[0], tilt[1], to.heading])
        };
        Push { place: None, rot, spin, velocity: Some(v), wake: self.wake(now, own, to, wrote) }
    }

    /// How fast its driver turns (rad/s), eased.
    fn rate(&mut self, now: u64, heading: f32) -> f32 {
        let (last, at, rate) = *self.turned.get_or_insert((heading, now, 0.0));
        let ms = now.saturating_sub(at);
        if ms < TURN_OVER_MS {
            return rate;
        }
        // After a while without a look there is nothing to measure.
        let seen = if ms > 500 { 0.0 } else { turn(last, heading) * 1000.0 / ms as f32 };
        let rate = rate + (seen - rate) * 0.5;
        self.turned = Some((heading, now, rate));
        rate
    }

    /// A body that came to rest hears neither its speed nor its pedals. Only the way it points.
    fn wake(&mut self, now: u64, own: &Body, to: &Pose, wrote: Option<[f32; 3]>) -> Option<f32> {
        let ahead = to.vel[1] * own.rot[2].cos() - to.vel[0] * own.rot[2].sin();
        let still = own.vel[0].hypot(own.vel[1]) < REST.0 && wrote.is_some_and(|w| w[0].hypot(w[1]) > REST.1);
        self.asleep = if own.on_wheels && still { self.asleep + 1 } else { 0 };
        let due = self.woken_at.is_none_or(|t| now.saturating_sub(t) >= WAKE_EVERY_MS);
        let go = self.asleep >= ASLEEP && due && ahead > REST.1 && ahead > 0.7 * to.vel[0].hypot(to.vel[1]);
        go.then(|| {
            self.woken_at = Some(now);
            ahead
        })
    }

    /// The driver's feet, on a copy: one that stands where it should is held there, or it would roll
    /// down a slope, or off with what is left of the throttle.
    fn feet(&self, d: Drive) -> Drive {
        let held = d.hand || d.brake > Drive::BRAKE / 2;
        if self.rests { Drive { hand: true, gas: if held { d.gas } else { 0 }, ..d } } else { d }
    }
}

/// From one pose of a vehicle to another.
fn between(a: &Pose, b: &Pose, f: f32) -> Pose {
    if f <= 0.0 {
        return *a;
    }
    let mix = |a: f32, b: f32| a + (b - a) * f;
    let way = |a: f32, b: f32| a + turn(a, b) * f;
    Pose {
        pos: [0, 1, 2].map(|k| mix(a.pos[k], b.pos[k])),
        vel: [0, 1, 2].map(|k| mix(a.vel[k], b.vel[k])),
        heading: way(a.heading, b.heading),
        rot: [way(a.rot[0], b.rot[0]), way(a.rot[1], b.rot[1])],
        ..*b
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
        CarInfo { net, model: Some(Model { model: 5, look: 0 }), pose: Some(pose(x, 0.0)), ahead: Some(pose(x, 0.0)), condition: None, paint: None }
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
    fn one_left_on_a_parking_place_is_given_back_and_stays() {
        let (mut g, mut c) = world();
        let mut view = View { session: 1, ..View::default() };
        g.seated.insert(ME, (CAR, -1));
        step(&mut c, &mut g, 0, &view);
        view.mine.insert(1, 40);
        view.owned.insert(40);
        step(&mut c, &mut g, 16, &view);
        g.seated.clear();
        let mut out = Vec::new();
        c.give_up(CAR, &mut out);
        assert_eq!(out, [Outgoing::Release { net: 40 }]);
        assert!(g.existing.contains(&CAR) && c.net_of(CAR).is_none());
        out.clear();
        c.give_up(CAR, &mut out);
        assert!(out.is_empty(), "once");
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
    fn the_colours_are_told_when_they_are_known_and_when_they_change() {
        let (mut g, mut c) = world();
        let mut view = View { session: 1, ..View::default() };
        g.seated.insert(ME, (CAR, -1));
        // Just made: the game does not say yet what it is.
        g.presets.insert(CAR, 0);
        step(&mut c, &mut g, 1_000, &view);
        view.mine.insert(1, 40);
        view.owned.insert(40);
        step(&mut c, &mut g, 1_016, &view);
        let looks = |out: &[Outgoing]| -> Vec<(u8, Vec<u8>)> {
            let of = out.iter().filter_map(|o| if let Outgoing::NodeOf { net: 40, node, data } = o { Some((*node, data.clone())) } else { None });
            of.filter(|n| matches!(n.0, NODE_MODEL | NODE_PAINT)).collect()
        };
        g.presets.insert(CAR, 77);
        let mut run = |g: &mut FakeGame, from: u64| (0..30).flat_map(|i| step(&mut c, g, from + i * 100, &view)).collect::<Vec<_>>();
        assert_eq!(looks(&run(&mut g, 2_100)), [(NODE_MODEL, Model { model: 5, look: 77 }.encode())]);
        g.paints.insert(CAR, [8, 9]);
        assert_eq!(looks(&run(&mut g, 6_000)), [(NODE_PAINT, seventh_proto::paint([8, 9]))]);
        assert!(looks(&run(&mut g, 10_000)).is_empty(), "once");
    }

    #[test]
    fn a_copy_is_asked_for_its_colours_until_it_has_them() {
        let (mut g, mut c) = world();
        let mut view = View { session: 1, cars: vec![info(9, 5.0)], ..View::default() };
        view.cars[0].model = Some(Model { model: 5, look: 77 });
        view.cars[0].paint = Some([8, 0]);
        let asked = |g: &FakeGame, what: &str| g.log.iter().filter(|l| l.starts_with(what)).count();
        let mut now = 0;
        let mut run = |g: &mut FakeGame, c: &mut Cars, view: &View, n: u32| (0..n).for_each(|_| {
            now += 100;
            step(c, g, now, view);
        });
        run(&mut g, &mut c, &view, 60);
        let car = c.handle(9).unwrap();
        assert_eq!((g.presets[&car], g.paints[&car], asked(&g, "preset"), asked(&g, "paint")), (77, [8, 0], 1, 1));
        // Known better later, while someone is in it: once they are out.
        view.cars[0].model = Some(Model { model: 5, look: 78 });
        view.riders = vec![(3, 9, -1)];
        run(&mut g, &mut c, &view, 30);
        assert_eq!(asked(&g, "preset"), 1);
        view.riders.clear();
        run(&mut g, &mut c, &view, 30);
        assert_eq!((g.presets[&car], asked(&g, "preset")), (78, 2));
        // One the game will not put on is not asked for forever.
        g.keeps_colours = true;
        view.cars[0].model = Some(Model { model: 5, look: 79 });
        run(&mut g, &mut c, &view, 200);
        assert_eq!(asked(&g, "preset"), 2 + LOOK_TRIES as usize);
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
            let a = w.step((t * 1000.0) as u64, &own, &p, &p, 10.0, false);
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
        assert!(w.step(13_000, &own, &pose(170.0, 9.0), &pose(170.0, 9.0), 70.0, false).place.is_some());
        assert!(w.step(13_016, &own, &pose(300.0, 9.0), &pose(300.0, 9.0), 10.0, false).place.is_some());
    }

    #[test]
    fn one_that_comes_nearer_at_speed_does_not_jump_where_it_is_no_longer_placed() {
        // 70 m/s, and what is smooth 70 ms late: 4.9 m between the two.
        let mut w = Wheels::default();
        let mut own = Body { pos: [-5.0, 0.0, 10.0], on_wheels: true, ..Body::default() };
        let (mut last, mut carried): (Option<f32>, Vec<bool>) = (None, vec![]);
        for i in 0..200 {
            let x = i as f32 * 70.0 * 0.016;
            let a = w.step(i * 16, &own, &pose(x - 4.9, 70.0), &pose(x, 70.0), 130.0 - i as f32 * 0.5, false);
            own.pos = a.place.unwrap_or(own.pos);
            own.vel = a.velocity.unwrap();
            own.pos[0] += own.vel[0] * 0.016;
            let off = own.pos[0] - x;
            assert!(last.is_none_or(|l| (off - l).abs() < 0.2), "{i}: from {last:?} to {off}");
            last = Some(off);
            carried.push(w.carried);
        }
        assert!(carried[0] && !carried[199]);
    }

    #[test]
    fn it_leans_on_its_own_springs_unless_the_driver_is_on_a_slope() {
        let mut w = Wheels { settled: true, ..Wheels::default() };
        let own = Body { pos: [0.0, 0.0, 10.0], rot: [0.01, 0.02, 0.0], on_wheels: true, ..Body::default() };
        let mut p = pose(0.0, 10.0);
        assert_eq!(w.step(0, &own, &p, &p, 5.0, false).rot, None);
        p.heading = 0.3;
        assert_eq!(w.step(16, &own, &p, &p, 5.0, false).rot, Some([0.01, 0.02, 0.3]));
        p.rot = [0.4, 0.0];
        assert_eq!(w.step(32, &own, &p, &p, 5.0, false).rot, Some([0.4, 0.0, 0.3]));
        // From inside, bit by bit.
        let r = w.step(48, &own, &p, &p, 0.0, true).rot.unwrap();
        assert!(r[2] > 0.05 && r[2] < 0.1, "{r:?}");
    }

    #[test]
    fn on_its_wheels_it_turns_by_its_spin_as_its_driver_does() {
        let mut w = Wheels { settled: true, ..Wheels::default() };
        let mut own = Body { pos: [0.0, 0.0, 10.0], on_wheels: true, ..Body::default() };
        // A steady bend at half a radian a second.
        for i in 0..200u64 {
            let mut p = pose(0.0, 10.0);
            p.heading = i as f32 * 0.016 * 0.5;
            own.vel = [10.0, 0.0, 0.0];
            let a = w.step(i * 16, &own, &p, &p, 0.0, true);
            assert_eq!(a.rot, None, "never written");
            own.rot[2] += a.spin.unwrap() * 0.016;
            if i > 60 {
                assert!((own.rot[2] - p.heading).abs() < 0.03, "{i}: {} for {}", own.rot[2], p.heading);
            }
        }
        // In the air, or standing: its angles are written as before.
        own.on_wheels = false;
        let far = Pose { heading: own.rot[2] + 0.1, ..pose(0.0, 10.0) };
        let a = w.step(3216, &own, &far, &far, 9.0, false);
        assert!(a.spin.is_none() && a.rot.is_some());
    }

    #[test]
    fn from_inside_it_goes_over_to_the_smooth_line_little_by_little() {
        let mut w = Wheels { settled: true, ..Wheels::default() };
        let (was, now) = (pose(8.0, 20.0), pose(10.0, 20.0));
        let mut own = Body { pos: [10.0, 0.0, 10.0], vel: [20.0, 0.0, 0.0], on_wheels: true, ..Body::default() };
        let first = w.step(0, &own, &was, &now, 0.0, true).velocity.unwrap();
        assert!(first[0] > 19.0, "no jerk when getting in: {first:?}");
        for i in 1..100 {
            w.step(i * 16, &own, &was, &now, 0.0, true);
        }
        own.pos[0] = 8.0;
        assert_eq!(w.step(1600, &own, &was, &now, 0.0, true).velocity, Some([20.0, 0.0, 0.0]));
    }

    #[test]
    fn a_knock_of_this_game_changes_nothing() {
        let mut w = Wheels { settled: true, ..Wheels::default() };
        let p = pose(0.0, 20.0);
        let mut own = Body { pos: [0.0, 0.0, 10.0], vel: [20.0, 0.0, 0.0], on_wheels: true, ..Body::default() };
        w.step(0, &own, &p, &p, 0.0, true);
        w.step(16, &own, &p, &p, 0.0, true);
        assert_eq!(w.knocks, 0);
        // Into something, and up over it.
        own = Body { pos: [0.0, 0.0, 10.2], vel: [6.0, 4.0, 5.0], ..own };
        let v = w.step(32, &own, &p, &p, 0.0, true).velocity.unwrap();
        assert_eq!((v, w.knocks), ([20.0, 0.0, 0.0], 1));
    }

    #[test]
    fn one_that_sleeps_is_rolled_forward() {
        let mut w = Wheels { settled: true, ..Wheels::default() };
        // Pointing along x, as it goes.
        let nose = -std::f32::consts::FRAC_PI_2;
        let own = Body { pos: [0.0, 0.0, 10.0], rot: [0.0, 0.0, nose], on_wheels: true, ..Body::default() };
        let go = Pose { heading: nose, ..pose(1.0, 8.0) };
        let woken: Vec<f32> = (0..32).filter_map(|i| w.step(i * 16, &own, &go, &go, 9.0, false).wake).collect();
        assert_eq!(woken.len(), 2, "again after a while: {woken:?}");
        assert!((woken[0] - 8.0).abs() < 0.01);
        // Backing up: not that way.
        let back = pose(-1.0, -8.0);
        let back = Pose { heading: nose, ..back };
        assert!((40..80).all(|i| w.step(i * 16, &own, &back, &back, 9.0, false).wake.is_none()));
    }

    #[test]
    fn a_copy_is_driven_with_its_drivers_pedals_until_it_is_mine() {
        let (mut g, mut c) = world();
        let gas = Drive { steer: 40, gas: 127, ..Drive::default() };
        let goes = |v: f32| Some(Pose { drive: Some(gas), ..pose(5.0, v) });
        let car = CarInfo { pose: goes(10.0), ahead: goes(10.0), ..info(9, 5.0) };
        let mut view = View { session: 1, cars: vec![car], riders: vec![(3, 9, -1)], driven: [9].into(), ..View::default() };
        step(&mut c, &mut g, 0, &view);
        step(&mut c, &mut g, 16, &view);
        assert!(g.pressed.is_empty(), "not while it is made");
        for t in (1800..2400).step_by(16) {
            step(&mut c, &mut g, t, &view);
        }
        let car = c.handle(9).unwrap();
        assert_eq!(g.pressed[&car], gas);
        assert!(g.whole.contains(&car), "and nothing here breaks it");
        // It stands: held where it is, whatever is left of the throttle.
        (view.cars[0].pose, view.cars[0].ahead) = (goes(0.0), goes(0.0));
        for t in (2400..2500).step_by(16) {
            step(&mut c, &mut g, t, &view);
        }
        assert_eq!(g.pressed[&car], Drive { gas: 0, hand: true, ..gas });
        // The player at its wheel, before the server says it is theirs.
        view.riders.clear();
        g.seated.insert(ME, (car, -1));
        step(&mut c, &mut g, 2600, &view);
        assert!(g.pressed.is_empty());
        view.cars.clear();
        view.owned.insert(9);
        g.pedals.insert(car, gas);
        let out = step(&mut c, &mut g, 2616, &view);
        assert!(!g.whole.contains(&car), "it breaks like any other of the player's");
        let sent = out.iter().find_map(|o| match o {
            Outgoing::MoveOf { net: 9, pose } => Some(pose.drive),
            _ => None,
        });
        assert_eq!(sent, Some(Some(gas)), "and its pedals are told");
        // Let go of by the others: nobody's.
        g.seated.clear();
        view.owned.clear();
        view.cars.push(CarInfo { ahead: goes(10.0), pose: goes(10.0), ..info(9, 5.0) });
        view.driven.clear();
        step(&mut c, &mut g, 2632, &view);
        assert!(g.whole.contains(&car));
        view.cars.clear();
        g.seated.insert(ME, (car, 0));
        step(&mut c, &mut g, 2648, &view);
        assert!(g.let_go.contains(&car) && !g.whole.contains(&car) && g.pressed.is_empty());
    }

    #[test]
    fn one_of_the_street_costs_nothing_while_it_stands_or_is_far() {
        let (mut g, mut c) = world();
        let to = |x: f32, v: f32| Some(Pose { drive: Some(Drive { gas: 90, ..Drive::default() }), ..pose(x, v) });
        let at = |x, v| View { session: 1, cars: vec![CarInfo { pose: to(x, v), ahead: to(x, v), ..info(9, x) }], driven: [9].into(), ..View::default() };
        let mut now = 0;
        let mut run = |c: &mut Cars, g: &mut FakeGame, view: &View| {
            for _ in 0..120 {
                now += 16;
                step(c, g, now, view);
            }
        };
        run(&mut c, &mut g, &at(5.0, 10.0));
        let car = c.handle(9).unwrap();
        assert!(g.pressed.contains_key(&car), "it rolls");
        run(&mut c, &mut g, &at(5.0, 0.0));
        assert!(!g.pressed.contains_key(&car), "it stands");
        run(&mut c, &mut g, &at(5.0, 10.0));
        assert!(g.pressed.contains_key(&car));
        run(&mut c, &mut g, &at(80.0, 10.0));
        assert!(!g.pressed.contains_key(&car), "it is placed");
    }

    #[test]
    fn without_the_spin_its_heading_is_written() {
        let (mut g, mut c) = world();
        g.no_spin = true;
        let to = Some(Pose { heading: 0.1, ..pose(5.0, 10.0) });
        let view = View { session: 1, cars: vec![CarInfo { pose: to, ahead: to, ..info(9, 5.0) }], ..View::default() };
        for t in (0..2200).step_by(16) {
            step(&mut c, &mut g, t, &view);
        }
        let car = c.handle(9).unwrap();
        g.rotations.insert(car, [0.0; 3]);
        step(&mut c, &mut g, 2216, &view);
        assert!(g.spins.contains_key(&car) && g.rotations[&car][2] == 0.1);
    }

    #[test]
    fn whoever_is_thrown_out_here_only_goes_back_in() {
        let (mut g, mut c) = world();
        let to = Some(pose(2.0, 12.0));
        let view = View { session: 1, cars: vec![CarInfo { pose: to, ahead: to, ..info(9, 2.0) }], riders: vec![(3, 9, -1)], driven: [9].into(), ..View::default() };
        for t in (0..1900).step_by(16) {
            step(&mut c, &mut g, t, &view);
        }
        let car = c.handle(9).unwrap();
        g.seated.insert(ME, (car, 0));
        step(&mut c, &mut g, 2000, &view);
        step(&mut c, &mut g, 2016, &view);
        assert!(g.seated_fast.contains(&ME));
        g.seated.clear();
        g.gait.ragdoll = true;
        assert!(step(&mut c, &mut g, 2032, &view).is_empty(), "the others are not told");
        step(&mut c, &mut g, 2048, &view);
        assert!(g.seated.is_empty() && g.seated_fast.contains(&ME), "not while falling, and unhurt");
        g.gait.ragdoll = false;
        step(&mut c, &mut g, 2064, &view);
        assert_eq!(g.seated[&ME], (car, 0));
        step(&mut c, &mut g, 2080, &view);
        // Its driver's game blew it up: whoever is in it goes with it.
        let mut wreck = view.clone();
        wreck.cars[0].condition = Some(Condition { flags: C_WRECK, body: 0, ..Condition::default() });
        step(&mut c, &mut g, 2096, &wreck);
        assert!(g.changed.iter().any(|w| matches!(w, Change::Blow { .. })) && !g.seated_fast.contains(&ME));
        g.seated.clear();
        step(&mut c, &mut g, 2112, &wreck);
        step(&mut c, &mut g, 2128, &wreck);
        assert!(g.seated.is_empty(), "not back into a wreck");
    }
}
