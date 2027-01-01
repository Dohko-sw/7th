//! One street for the players who are near each other: whatever of it another player can see is the
//! same one in every game. Each of its people and vehicles is made by one game, which shares it;
//! the others show it, the vehicles through [`crate::cars`] and the people through
//! [`crate::remotes`].
//!
//! - **Who makes them.** Of the players near a place, the game of one makes its street
//!   ([`crate::crowd::Areas`]): the lowest number, a passenger after everybody else. The others'
//!   make fewer the more of their surroundings are that one's, down to none.
//! - **What is there already** when two come near each other stays, shared, and goes on belonging to
//!   the game that made it. Only when they meet at once (one arrives, joins or leaves a home) are
//!   there two whole streets in one place: then all but one game take theirs away.
//! - **Who leaves** gives what they made to the players who stay with it ([`Outgoing::Give`]).
//!
//! - **Nobody drives about.** Vehicles stand where they are parked and the players drive; those the
//!   game's own people drive are not made, and one that comes anyway goes. What scripts make, an
//!   event of the street or the police after someone, is not touched.
//! - **Nor flies about.** The planes and helicopters of the game's people go as far as they can be
//!   seen, a script's too, unless the police is after the player. One that stands stays.
//!
//! Alone, the rest of a player's street is the game's own and nothing is sent.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

use seventh_proto::{ENTITY_PED, Model, NODE_HEALTH, NODE_MODEL, NODE_VEHICLE, Pose};

use crate::cars::{Cars, DRIVER, View};
use crate::crowd::{Areas, Kind, Near, SLACK_M};
use crate::natives::{Entity, Game, pose_flags};
use crate::net::Outgoing;
use crate::remotes::RemotePeds;

/// How far around a player the street is theirs to make.
pub const RADIUS_M: f32 = 200.0;
/// Shared are the vehicles this near to another player, and the people on foot. Vehicles from
/// farther than they are made by the game: there before they can be seen to appear.
const CARS_SEEN_M: f32 = 180.0;
const PEOPLE_SEEN_M: f32 = 120.0;
/// How far this game's own are looked for.
const LOOK_M: f32 = 330.0;
/// Another player who is there all of a sudden and nearer than this: two streets in one place.
const MEET_M: f32 = 280.0;
const MEET_MS: u64 = 9_000;
/// Shared at once, the player's own vehicles aside; the server takes 200 of a player.
pub const CARS_MOST: usize = 50;
pub const PEOPLE_MOST: usize = 80;
/// One of ours that is not shared is not left standing this near another player.
const ALONE_M: f32 = 120.0;
/// Two vehicles in one spot: one of them goes.
const SAME_SPOT_M: f32 = 2.5;
/// Given away: farther from here than this, and nearer than that to who gets it.
const GIVE_FROM_M: f32 = 170.0;
const GIVE_TO_M: f32 = 130.0;
const GIVE_AGAIN_MS: u64 = 2_000;
const CHOOSE_EVERY_MS: u64 = 200;
/// Alone, only for those that drive about.
const LOOK_EVERY_MS: u64 = 1_000;
const EMPTY_EVERY_MS: u64 = 250;
/// Aircraft are seen from farther than anything of the street is made.
const SKY_M: f32 = 6_000.0;
const SKY_EVERY_MS: u64 = 1_500;
/// One nobody is seen to fly is in flight from this speed on, metres a second.
const FLIES_MPS: f32 = 12.0;
/// New ones in one choice: the server takes so many claims a second.
pub const NEW_AT_ONCE: usize = 8;
const WALKS_EVERY_MS: u64 = 120;
const STANDS_EVERY_MS: u64 = 1_000;
const CLAIM_AGAIN_MS: u64 = 5_000;
/// Nothing of the other game's street for this long: ours is made again.
const NONE_CAME_MS: u64 = 20_000;
/// One given to this game that the game does not know after this long is not there.
const ADOPTED_MS: u64 = 3_000;
/// How fast a driver given to this game goes on at least, and at most.
const DRIVES_MPS: (f32, f32) = (12.0, 40.0);
/// The claims for people are numbered from here, those for vehicles from 1.
const LOCALS: u16 = 0x8000;
/// A passenger's street is made by their driver's game.
const PASSENGER: u32 = 0x1_0000;

static OFF: AtomicBool = AtomicBool::new(false);

/// `/pnj`: shared or not, for this player. What it is now.
pub(crate) fn switch() -> bool {
    !OFF.fetch_xor(true, Ordering::Relaxed)
}

/// One of this game's people that the others are shown.
#[derive(Debug)]
struct Shared {
    ped: Entity,
    local: u16,
    net: Option<u16>,
    asked_at: u64,
    model: Model,
    said: bool,
    seat: (u16, i8),
    dead: bool,
    sent: Option<(Pose, u64)>,
}

/// Another player: their number, their rank ([`PASSENGER`]) and where they are.
type Other = (u16, u32, [f32; 3]);

#[derive(Debug)]
pub struct Street {
    areas: Areas,
    /// By the engine's id: a handle may come again for another.
    people: BTreeMap<u32, Shared>,
    /// Given to this game, until the engine's id of each is known.
    adopted: Vec<Shared>,
    session: u32,
    next_local: u16,
    choose_at: u64,
    empty_at: u64,
    /// The other players there in the last frame, and until when their street and ours are sorted.
    known: BTreeSet<u16>,
    meets_until: u64,
    /// The last time any of the others' street was here, or it was not theirs to make.
    came_at: u64,
    /// Those that go: ours, seen by nobody else, where the street is another's.
    go: Vec<Entity>,
    /// Someone's guards that this game makes: shared though they are not the street's, and never
    /// another game's.
    pub(crate) posts: BTreeSet<Entity>,
    given_at: BTreeMap<u16, u64>,
    full: bool,
    last_car: Option<Entity>,
    said: Option<bool>,
    sky_at: u64,
    /// Models of aircraft the log knows.
    flown: BTreeSet<u64>,
}

impl Default for Street {
    fn default() -> Self {
        Street {
            areas: Areas::new(RADIUS_M),
            people: BTreeMap::new(),
            adopted: Vec::new(),
            session: 0,
            next_local: LOCALS,
            choose_at: 0,
            empty_at: 0,
            known: BTreeSet::new(),
            meets_until: 0,
            came_at: 0,
            go: Vec::new(),
            posts: BTreeSet::new(),
            given_at: BTreeMap::new(),
            full: false,
            last_car: None,
            said: None,
            sky_at: 0,
            flown: BTreeSet::new(),
        }
    }
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

fn nearest(others: &[Other], p: [f32; 3]) -> (u16, f32) {
    others.iter().map(|o| (o.0, d2(o.2, p).sqrt())).fold((0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a })
}

impl Street {
    #[cfg(test)]
    pub(crate) fn given(&self) -> Vec<Entity> {
        self.adopted.iter().map(|s| s.ped).collect()
    }

    /// What the server calls one of ours, once it is shared.
    pub(crate) fn net_of(&self, ped: Entity) -> Option<u16> {
        self.people.values().find(|p| p.ped == ped && p.said)?.net
    }

    pub fn shared(&self) -> usize {
        self.people.len()
    }

    /// Out of the world: the game's own street again.
    pub fn clear(&mut self, g: &mut impl Game) {
        self.people.clear();
        self.adopted.clear();
        self.known.clear();
        self.go.clear();
        self.full = false;
        self.areas.step(&[]);
        g.fill_streets(1.0);
    }

    /// One frame, before [`Cars::update`]. `me`: my number; `others`: the other players and where
    /// they are; `passers`: the people of their street that show here.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        g: &mut impl Game,
        now: u64,
        ped: Entity,
        me: (u16, [f32; 3]),
        others: &[(u16, [f32; 3])],
        passers: &mut RemotePeds,
        view: &View,
        cars: &mut Cars,
        out: &mut Vec<Outgoing>,
    ) {
        if self.session != view.session {
            self.session = view.session;
            self.people.clear();
            self.adopted.clear();
        }
        cars.renew(now, view, out);
        self.answers(now, view, out);
        self.handed(g, now, view, passers);
        cars.people.clear();
        cars.people.extend(self.people.values().chain(&self.adopted).filter_map(|p| p.net));

        let on = !OFF.load(Ordering::Relaxed);
        // Whose driver is a player: that one's game makes the street.
        let mine = cars.seat().filter(|s| view.riders.iter().any(|r| (r.1, r.2) == (s.0, DRIVER)));
        let driven = |id: u16| {
            let sits = view.riders.iter().find(|r| r.0 == id).filter(|r| r.2 != DRIVER);
            sits.is_some_and(|s| cars.seat() == Some((s.1, DRIVER)) || view.riders.iter().any(|r| (r.1, r.2) == (s.1, DRIVER)))
        };
        let rank = |id: u16, passenger: bool| id as u32 + if passenger { PASSENGER } else { 0 };
        let rest: Vec<Other> = others.iter().filter(|_| on).map(|&(id, at)| (id, rank(id, driven(id)), at)).collect();
        let me = (rank(me.0, mine.is_some_and(|s| s.1 != DRIVER)), me.1);
        self.areas.step(&rest.iter().map(|o| (o.1, o.2)).chain([me]).collect::<Vec<_>>());

        if rest.iter().any(|o| !self.known.contains(&o.0) && d2(o.2, me.1) < MEET_M * MEET_M) {
            self.meets_until = now + MEET_MS;
        }
        self.known = rest.iter().map(|o| o.0).collect();

        if self.choose_at <= now {
            self.choose_at = now + if rest.is_empty() { LOOK_EVERY_MS } else { CHOOSE_EVERY_MS };
            self.choose(g, now, me, &rest, view, cars, out);
        }
        self.make_room(g, now, ped, me, &rest, view, cars);
        self.clear_sky(g, now, ped, me.1, cars);
        self.send(g, now, out);
    }

    /// Fewer are made where another's game makes them, and those of ours that are one too many go.
    #[allow(clippy::too_many_arguments)]
    fn make_room(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: (u32, [f32; 3]), others: &[Other], view: &View, cars: &Cars) {
        let part = if others.is_empty() { 1.0 } else { self.areas.part(me.0) };
        if part > 0.0 || view.passers > 0 {
            self.came_at = now;
        }
        // Whose place it is may not share.
        let none = now.saturating_sub(self.came_at) >= NONE_CAME_MS;
        let around = part == 0.0 && !none;
        if self.said != Some(around) {
            self.said = Some(around);
            tracing::info!(
                "online: the street here is {}: {} vehicles and {} people of ours are shared, {} vehicles and {} people are the others'",
                if around { "made by another player's game" } else { "this game's" },
                cars.street().count(),
                self.people.len(),
                view.cars.len(),
                view.passers
            );
        }
        // Every frame: fewer is asked for a frame at a time, and what was told to go is looked after
        // there.
        g.fill_streets(if self.full { 0.0 } else if none { 1.0 } else { part });
        let riding = g.vehicle_of(ped);
        self.last_car = riding.or(self.last_car);
        // The police after the player are the game's own too: not while they are.
        if self.empty_at > now || self.go.is_empty() || g.facts(ped).stars > 0 {
            return;
        }
        self.empty_at = now + EMPTY_EVERY_MS;
        let boarding = g.boarding(ped).and_then(|v| v.0);
        let mut keep: Vec<Entity> = [self.last_car, boarding].into_iter().flatten().collect();
        keep.extend(self.people.values().map(|p| p.ped).chain(cars.street()));
        let Some(near) = g.streets(me.1, LOOK_M) else { return };
        let go = std::mem::take(&mut self.go);
        let far = near.iter().filter(|n| go.contains(&n.handle)).map(|n| d2(n.pos, me.1)).fold(0.0, f32::max);
        keep.extend(near.iter().map(|n| n.handle).filter(|h| !go.contains(h)));
        if far > 0.0 {
            g.empty_streets(me.1, far.sqrt() + 1.0, &keep);
        }
    }

    /// The aircraft of the game's own people go, with who is aboard.
    fn clear_sky(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: [f32; 3], cars: &Cars) {
        if self.sky_at > now {
            return;
        }
        self.sky_at = now + SKY_EVERY_MS;
        // The helicopters of the police come after who robbed.
        if g.facts(ped).stars > 0 {
            return;
        }
        let Some(near) = g.streets(me, SKY_M) else { return };
        let aboard = |v: Entity| near.iter().filter(move |n| n.ride.is_some_and(|r| r.vehicle == v));
        for n in near.iter().filter(|n| n.kind == Kind::Vehicle && !n.train && !cars.has(n.handle) && self.last_car != Some(n.handle)) {
            if aboard(n.handle).any(|p| p.player || self.posts.contains(&p.handle)) || !g.is_aircraft(n.model) {
                continue;
            }
            let flown = aboard(n.handle).any(|p| !p.dead && p.ride.is_some_and(|r| r.seat == i32::from(DRIVER)));
            let mut moves = || g.velocity(n.handle).is_some_and(|v| d2(v, [0.0; 3]) > FLIES_MPS * FLIES_MPS);
            if !flown && !moves() {
                continue;
            }
            if self.flown.insert(n.model) {
                let of = if n.mission { "a script's" } else { "the game's own" };
                tracing::info!("online: an aircraft, {of}, is taken out of the sky: {}", seventh_house::vehicles::name(n.model));
            }
            aboard(n.handle).for_each(|p| g.delete_ped(p.handle));
            g.delete_vehicle(n.handle);
        }
    }

    /// What the server moved from one game to another.
    fn handed(&mut self, g: &mut impl Game, now: u64, view: &View, passers: &mut RemotePeds) {
        // Ours no more: the copy of theirs is made in its place.
        self.people.retain(|_, p| {
            let gone = p.net.is_some_and(|net| p.said && !view.owned.contains(&net));
            if gone {
                g.delete_ped(p.ped);
            }
            !gone
        });
        self.adopted.retain(|p| now.saturating_sub(p.asked_at) < ADOPTED_MS);
        let known = |s: &Self, net: u16| s.people.values().chain(&s.adopted).any(|p| p.net == Some(net));
        let new: Vec<u16> = view.owned.iter().copied().filter(|&n| passers.get(n).is_some() && !known(self, n)).collect();
        for net in new {
            // Not here yet: given back, as nobody ours.
            let Some((ped, model, sits)) = passers.give_up(now, net) else { continue };
            let drives = sits.filter(|s| s.1 == DRIVER).map(|(car, _)| {
                let v = g.velocity(car).unwrap_or_default();
                (car, v[0].hypot(v[1]).clamp(DRIVES_MPS.0, DRIVES_MPS.1))
            });
            g.make_real(ped, sits.is_some(), drives);
            // Where it sits is told again: the vehicle's number is the same.
            let model = Model { model, look: 0 };
            self.adopted.push(Shared { ped, local: 0, net: Some(net), asked_at: now, model, said: true, seat: (0, 0), dead: false, sent: None });
        }
    }

    /// The numbers the server gave.
    fn answers(&mut self, now: u64, view: &View, out: &mut Vec<Outgoing>) {
        for p in self.people.values_mut() {
            p.net = p.net.or_else(|| view.mine.get(&p.local).copied());
            match p.net {
                None if now.saturating_sub(p.asked_at) >= CLAIM_AGAIN_MS => {
                    (p.local, p.asked_at) = (number(&mut self.next_local), now);
                    out.push(Outgoing::Claim { local: p.local, kind: ENTITY_PED });
                }
                Some(net) if !p.said => {
                    p.said = true;
                    out.push(Outgoing::NodeOf { net, node: NODE_MODEL, data: p.model.encode() });
                }
                _ => {}
            }
        }
    }

    /// Which of ours the others are shown, which go, and which are given away.
    #[allow(clippy::too_many_arguments)]
    fn choose(&mut self, g: &mut impl Game, now: u64, me: (u32, [f32; 3]), others: &[Other], view: &View, cars: &mut Cars, out: &mut Vec<Outgoing>) {
        self.go.clear();
        // It cannot be told now: as it was.
        let Some(mut near) = g.streets(me.1, LOOK_M) else { return };
        // Shared or not, they go from here, and so from the others'.
        let driven = self.driven(&near);
        near.retain(|n| {
            let goes = driven.contains(&n.handle) || n.ride.is_some_and(|r| driven.contains(&r.vehicle));
            if goes {
                self.go.push(n.handle);
            }
            !goes
        });
        if others.is_empty() {
            near.clear();
        }
        for p in std::mem::take(&mut self.adopted) {
            match near.iter().find(|n| n.handle == p.ped) {
                Some(n) => drop(self.people.insert(n.id, p)),
                None => self.adopted.push(p),
            }
        }
        let meets = now < self.meets_until;
        let ours = |n: &Near| !meets || self.areas.keeps(me.0, n.pos);
        // Those another player sees, the nearest to them first and those shared already before new
        // ones.
        let rank = |n: &Near, shared: bool, seen: f32| {
            let d = nearest(others, n.pos).1;
            let most = seen + if shared { SLACK_M } else { 0.0 };
            (d <= most && (shared || ours(n))).then_some(if shared { 0.7 * d } else { d })
        };
        let first = |mut v: Vec<(f32, Near)>, most: usize| {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let full = v.len() >= most;
            v.truncate(most);
            (v.into_iter().map(|n| n.1).collect::<Vec<_>>(), full)
        };
        // One of theirs stands in the same spot: of two shared ones the lower rank's stays.
        let theirs: Vec<([f32; 3], u32)> = view.cars.iter().filter(|c| !view.owned.contains(&c.net)).filter_map(|c| {
            let owner = view.owners.get(&c.net)?;
            Some((c.pose?.pos, others.iter().find(|o| o.0 == *owner).map_or(0, |o| o.1)))
        }).collect();
        let in_the_way = |n: &Near, shared: bool| {
            theirs.iter().any(|t| (!shared || t.1 < me.0) && d2(t.0, n.pos) < SAME_SPOT_M * SAME_SPOT_M)
        };
        let vehicles: Vec<(Near, bool)> = near
            .iter()
            .filter(|n| n.kind == Kind::Vehicle && !n.train && !cars.has(n.handle))
            .map(|n| (*n, cars.shares(n.handle)))
            .filter(|(n, shared)| *shared || !n.mission)
            .collect();
        let seen = vehicles.iter().filter(|(n, shared)| (*shared || !n.dead) && !in_the_way(n, *shared));
        let (chosen, full) = first(seen.filter_map(|(n, shared)| Some((rank(n, *shared, CARS_SEEN_M)?, *n))).collect(), CARS_MOST);
        for (n, _) in &vehicles {
            let d = nearest(others, n.pos).1;
            let lone = !chosen.iter().any(|c| c.handle == n.handle);
            if lone && (!ours(n) || in_the_way(n, false) || full && d < ALONE_M) {
                self.go.push(n.handle);
            }
        }
        cars.share(g, now, &chosen, out);

        let people = near.iter().filter(|n| n.kind == Kind::Person && !n.player).filter_map(|n| {
            let shared = self.people.contains_key(&n.id);
            if self.posts.contains(&n.handle) {
                let d = nearest(others, n.pos).1;
                return ((shared || !n.dead) && d <= PEOPLE_SEEN_M + if shared { SLACK_M } else { 0.0 }).then_some((0.1 * d, *n));
            }
            if !shared && (n.dead || n.mission) {
                return None;
            }
            match n.ride {
                // In a vehicle that is not shared they would stand in the road. One given to this
                // game comes with its people.
                Some(r) => (cars.shares(r.vehicle) || shared && cars.net_of(r.vehicle).is_some()).then(|| (0.3 * nearest(others, n.pos).1, *n)),
                None => Some((rank(n, shared, PEOPLE_SEEN_M)?, *n)),
            }
        });
        let (people, crowded) = first(people.collect(), PEOPLE_MOST);
        for n in near.iter().filter(|n| n.kind == Kind::Person && !n.player && !n.mission && !self.posts.contains(&n.handle) && n.ride.is_none()) {
            let lone = !people.iter().any(|p| p.id == n.id);
            if lone && (!ours(n) || crowded && nearest(others, n.pos).1 < ALONE_M) {
                self.go.push(n.handle);
            }
        }
        self.full = full || crowded;

        self.people.retain(|id, p| {
            let stays = people.iter().any(|n| n.id == *id);
            if !stays {
                out.extend(p.net.map(|net| Outgoing::Release { net }));
            }
            stays
        });
        let mut new = 0;
        for n in &people {
            if let Some(p) = self.people.get_mut(&n.id) {
                let seat = n.ride.map_or(Some((0, 0)), |r| Some((cars.net_of(r.vehicle)?, r.seat.clamp(-1, 15) as i8)));
                if let (Some(net), Some(seat)) = (p.net, seat) {
                    if p.seat != seat {
                        p.seat = seat;
                        out.push(Outgoing::NodeOf { net, node: NODE_VEHICLE, data: seventh_proto::vehicle(seat.0, seat.1) });
                    }
                    if n.dead && !p.dead {
                        p.dead = true;
                        out.push(Outgoing::NodeOf { net, node: NODE_HEALTH, data: seventh_proto::health(0, true) });
                    }
                }
            } else if new < NEW_AT_ONCE {
                new += 1;
                let local = number(&mut self.next_local);
                out.push(Outgoing::Claim { local, kind: ENTITY_PED });
                let model = Model { model: n.model, look: g.look_of(n.handle).unwrap_or(0) };
                self.people.insert(
                    n.id,
                    Shared { ped: n.handle, local, net: None, asked_at: now, model, said: false, seat: (0, 0), dead: false, sent: None },
                );
            }
        }
        self.give(now, me.1, others, &near, view, cars, out);
    }

    /// The vehicles the game's own people drive about. One with a player, a script's person or a guard
    /// aboard, or that the player had or gets in, is none of them.
    fn driven(&self, near: &[Near]) -> BTreeSet<Entity> {
        let aboard = |n: &Near| n.ride.map(|r| r.vehicle);
        let theirs = |n: &Near| n.player || n.mission || self.posts.contains(&n.handle);
        let not: BTreeSet<Entity> = near.iter().filter(|n| theirs(n)).filter_map(aboard).chain(self.last_car).collect();
        let drives = |n: &&Near| n.kind == Kind::Person && !n.dead && n.ride.is_some_and(|r| r.seat == i32::from(DRIVER));
        let made: BTreeSet<Entity> = near.iter().filter(|n| n.kind == Kind::Vehicle && !n.mission && !n.train).map(|n| n.handle).collect();
        near.iter().filter(drives).filter_map(aboard).filter(|v| made.contains(v) && !not.contains(v)).collect()
    }

    /// Those this player goes away from while another stays near them. A vehicle goes with its people.
    #[allow(clippy::too_many_arguments)]
    fn give(&mut self, now: u64, me: [f32; 3], others: &[Other], near: &[Near], view: &View, cars: &Cars, out: &mut Vec<Outgoing>) {
        self.given_at.retain(|_, at| now.saturating_sub(*at) < GIVE_AGAIN_MS);
        let to = |n: &Near| {
            let (id, d) = nearest(others, n.pos);
            (d <= GIVE_TO_M && d2(n.pos, me).sqrt() >= GIVE_FROM_M).then_some(id)
        };
        for n in near.iter().filter(|n| !n.dead && !self.posts.contains(&n.handle)) {
            let net = match n.kind {
                Kind::Vehicle => cars.net_of(n.handle).filter(|&net| cars.of_street(net).is_some() && !view.riders.iter().any(|r| r.1 == net)),
                Kind::Person if n.ride.is_none() => self.people.get(&n.id).and_then(|p| p.net),
                Kind::Person => None,
            };
            let (Some(net), Some(to)) = (net, to(n)) else { continue };
            if self.given_at.contains_key(&net) {
                continue;
            }
            self.given_at.insert(net, now);
            out.push(Outgoing::Give { net, to });
            let aboard = self.people.values().filter(|p| n.kind == Kind::Vehicle && p.seat.0 == net);
            out.extend(aboard.filter_map(|p| p.net).map(|net| Outgoing::Give { net, to }));
        }
    }

    fn send(&mut self, g: &mut impl Game, now: u64, out: &mut Vec<Outgoing>) {
        for p in self.people.values_mut() {
            let Some(net) = p.net else { continue };
            let since = p.sent.map_or(u64::MAX, |s| now.saturating_sub(s.1));
            // Seated or dead, only so as to be known of.
            let every = if p.seat.0 != 0 || p.dead { STANDS_EVERY_MS } else { WALKS_EVERY_MS };
            if since < every {
                continue;
            }
            let (Some(pos), Some(heading)) = (g.coords(p.ped), g.heading(p.ped)) else { continue };
            let vel = g.velocity(p.ped).unwrap_or_default();
            let same = p.sent.is_some_and(|(s, _)| {
                d2(s.pos, pos) < 0.05 * 0.05 && vel[0].hypot(vel[1]) < 0.15 && seventh_proto::turn(s.heading, heading).abs() < 0.1
            });
            if same && since < STANDS_EVERY_MS {
                continue;
            }
            let pose = Pose { pos, heading, vel, flags: pose_flags(g.gait(p.ped)), ..Pose::default() };
            p.sent = Some((pose, now));
            out.push(Outgoing::MoveOf { net, pose });
        }
    }
}

fn number(next: &mut u16) -> u16 {
    *next = next.wrapping_add(1).max(LOCALS);
    *next
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::crowd::Ride;
    use crate::remotes::fake::FakeGame;

    const ME: Entity = [0x5EED, 1];
    const AT: [f32; 3] = [0.0, 0.0, 10.0];

    fn someone(id: u32, kind: Kind, x: f32) -> Near {
        Near {
            handle: [id as u64, 0],
            id,
            kind,
            model: 0x100 + id as u64,
            pos: [x, 0.0, 10.0],
            heading: 0.0,
            mission: false,
            player: false,
            dead: false,
            train: false,
            ride: None,
        }
    }

    pub(crate) fn a_car() -> Near {
        someone(77, Kind::Vehicle, 2.0)
    }

    struct Run {
        g: FakeGame,
        s: Street,
        cars: Cars,
        view: View,
        now: u64,
        nets: u16,
        passers: RemotePeds,
        at: [f32; 3],
    }

    impl Run {
        fn new() -> Run {
            Run { g: FakeGame::in_world(), s: Street::default(), cars: Cars::default(), view: View { session: 1, ..View::default() }, now: 0, nets: 100, passers: RemotePeds::default(), at: AT }
        }

        fn add(&mut self, n: Near) {
            self.g.add_vehicle(n.handle, n.model, n.pos);
            self.g.street.push(n);
        }

        /// One frame, the claims answered at once.
        fn step(&mut self, me: u16, others: &[(u16, [f32; 3])]) -> Vec<Outgoing> {
            self.now += 100;
            let mut out = Vec::new();
            self.s.step(&mut self.g, self.now, ME, (me, self.at), others, &mut self.passers, &self.view, &mut self.cars, &mut out);
            self.cars.update(&mut self.g, self.now, ME, self.at, &self.view, &mut out);
            for o in &out {
                match o {
                    Outgoing::Claim { local, .. } => {
                        self.nets += 1;
                        self.view.mine.insert(*local, self.nets);
                        self.view.owned.insert(self.nets);
                    }
                    Outgoing::Release { net } => {
                        self.view.owned.remove(net);
                    }
                    _ => {}
                }
            }
            out
        }
    }

    #[test]
    fn alone_nothing_is_shared_nor_changed() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Person, 5.0));
        let out: Vec<_> = (0..10).flat_map(|_| r.step(4, &[])).collect();
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Claim { .. })), "{out:?}");
        assert!(r.g.filled.iter().all(|f| *f == 1.0) && r.g.emptied.is_empty());
    }

    #[test]
    fn nobody_drives_about_but_scripts_and_players() {
        let mut r = Run::new();
        let sits = |id: u32, car: u64, seat: i32| Near { ride: Some(Ride { vehicle: [car, 0], seat }), ..someone(id, Kind::Person, 20.0) };
        for (id, x) in [(1, 20.0), (2, 30.0), (3, 40.0), (4, 50.0), (5, 60.0), (6, 70.0)] {
            r.add(someone(id, Kind::Vehicle, x));
        }
        // 1: one of the game's own at the wheel, and a passenger. 2: parked. 3: an event's. 4: a
        // player's lift. 5: somebody sits in it. 6: someone's guard.
        for p in [sits(11, 1, -1), sits(12, 1, 0), Near { mission: true, ..sits(13, 3, -1) }, sits(14, 4, -1), Near { player: true, ..sits(15, 4, 0) }, sits(16, 5, 0), sits(17, 6, -1)] {
            r.add(p);
        }
        r.add(someone(20, Kind::Person, 8.0));
        r.s.posts.insert([17, 0]);
        for others in [&[][..], &[(9u16, [30.0, 0.0, 10.0])][..]] {
            r.g.emptied.clear();
            (0..12).for_each(|_| drop(r.step(4, others)));
            for id in [1, 11, 12] {
                assert!(goes(&r, id) && !r.cars.shares([id, 0]) && r.s.net_of([id, 0]).is_none(), "{id}");
            }
            assert!((2..7).chain([13, 14, 16, 17, 20]).all(|id| !goes(&r, id)));
        }
        assert!((2..5).all(|id| r.cars.shares([id, 0])), "what stays is shared");
    }

    #[test]
    fn what_another_player_sees_is_shared_with_who_sits_where() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Vehicle, 20.0));
        let driver = Near { ride: Some(Ride { vehicle: [1, 0], seat: 0 }), ..someone(2, Kind::Person, 20.0) };
        r.add(driver);
        r.add(someone(3, Kind::Person, 8.0));
        // Not ours to share: a script's, a player, a dead person, one nobody else is near of.
        r.add(Near { mission: true, ..someone(4, Kind::Person, 9.0) });
        r.add(Near { player: true, ..someone(5, Kind::Person, 9.0) });
        r.add(Near { dead: true, ..someone(6, Kind::Person, 9.0) });
        r.add(someone(7, Kind::Person, -140.0));
        let other = [(9u16, [30.0, 0.0, 10.0])];
        let out: Vec<_> = (0..12).flat_map(|_| r.step(4, &other)).collect();
        assert_eq!(out.iter().filter(|o| matches!(o, Outgoing::Claim { .. })).count(), 3, "{out:?}");
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Release { .. })), "{out:?}");
        let car = r.cars.net_of([1, 0]).unwrap();
        assert!(out.iter().any(|o| matches!(o, Outgoing::NodeOf { node: NODE_VEHICLE, data, .. } if *data == seventh_proto::vehicle(car, 0))));
        assert!(out.iter().any(|o| matches!(o, Outgoing::MoveOf { net, .. } if *net == car)));
        assert!(r.g.emptied.is_empty() && r.g.filled.iter().all(|f| *f == 1.0), "this game goes on making them");
        // One dies: the others are told.
        r.g.street.iter_mut().find(|n| n.id == 3).unwrap().dead = true;
        let out: Vec<_> = (0..4).flat_map(|_| r.step(4, &other)).collect();
        assert!(out.iter().any(|o| matches!(o, Outgoing::NodeOf { node: NODE_HEALTH, .. })));
        // The other player leaves: nothing is shared any more, and nothing here is touched.
        let out: Vec<_> = (0..4).flat_map(|_| r.step(4, &[])).collect();
        let given: std::collections::BTreeSet<u16> = out.iter().filter_map(|o| if let Outgoing::Release { net } = o { Some(*net) } else { None }).collect();
        assert_eq!(given.len(), 3);
        assert!(r.g.deleted.is_empty() && r.g.let_go.is_empty());
    }

    #[test]
    fn nobody_flies_about_but_players_and_the_police() {
        let mut r = Run::new();
        const HELI: u64 = 0xF1;
        r.g.aircraft.insert(HELI);
        let sits = |id: u32, car: u64, seat: i32| Near { ride: Some(Ride { vehicle: [car, 0], seat }), ..someone(id, Kind::Person, 900.0) };
        let air = |id: u32, x: f32| Near { model: HELI, ..someone(id, Kind::Vehicle, x) };
        // 1: the game's own, far off. 2: a script's. 3: it stands. 4: a player is aboard. 5: nobody
        // is seen in it, and it moves. 6: a car.
        for n in [air(1, 2_000.0), Near { mission: true, ..air(2, 900.0) }, air(3, 40.0), air(4, 50.0), air(5, 1_500.0), someone(6, Kind::Vehicle, 900.0)] {
            r.add(n);
        }
        for p in [sits(11, 1, -1), sits(12, 1, 0), Near { mission: true, ..sits(13, 2, -1) }, sits(14, 4, -1), Near { player: true, ..sits(15, 4, 0) }, sits(16, 6, -1)] {
            r.add(p);
        }
        r.g.velocities.insert([5, 0], [60.0, 0.0, 0.0]);
        let there = |r: &mut Run| (1..=6).filter(|i| r.g.entity_exists([*i, 0])).collect::<Vec<u64>>();
        r.g.facts.stars = 1;
        (0..20).for_each(|_| drop(r.step(4, &[])));
        assert_eq!(there(&mut r), [1, 2, 3, 4, 5, 6], "not while the police is after them");
        r.g.facts.stars = 0;
        (0..20).for_each(|_| drop(r.step(4, &[])));
        assert_eq!(there(&mut r), [3, 4, 6]);
    }

    fn goes(r: &Run, id: u64) -> bool {
        r.g.emptied.last().is_some_and(|e| !e.2.contains(&[id, 0]))
    }

    #[test]
    fn two_who_meet_at_once_keep_one_street_but_the_police() {
        // The other one has the lower number, and is there when we come.
        let mut r = Run::new();
        r.add(someone(1, Kind::Person, 5.0));
        r.add(someone(3, Kind::Vehicle, 230.0));
        let other = [(2u16, [10.0, 0.0, 10.0])];
        r.g.facts.stars = 2;
        let out: Vec<_> = (0..5).flat_map(|_| r.step(4, &other)).collect();
        assert_eq!(out.iter().filter(|o| matches!(o, Outgoing::Claim { .. })).count(), 0, "one is in their place, the other seen by nobody: {out:?}");
        assert!(r.g.filled.iter().all(|f| *f == 0.0) && r.g.filled.len() == 5 && r.g.emptied.is_empty());
        r.g.facts.stars = 0;
        r.g.getting_in = Some((Some([9, 0]), -1));
        (0..5).for_each(|_| drop(r.step(4, &other)));
        assert!(goes(&r, 1) && !goes(&r, 3) && !goes(&r, 9), "{:?}", r.g.emptied.last());
        // Both sorted: what this game makes from now on is the only one of its kind, and shared.
        r.now += MEET_MS;
        r.g.street.retain(|n| n.id != 1);
        r.g.emptied.clear();
        r.add(someone(5, Kind::Person, 6.0));
        let out: Vec<_> = (0..5).flat_map(|_| r.step(4, &other)).collect();
        assert_eq!(out.iter().filter(|o| matches!(o, Outgoing::Claim { .. })).count(), 1, "{out:?}");
        assert!(r.g.emptied.is_empty());
        // Alone again: its own street is back, once.
        r.g.filled.clear();
        (0..5).for_each(|_| drop(r.step(4, &[])));
        assert_eq!(r.g.filled, [1.0; 5]);
        // And when the other shares none.
        r.g.filled.clear();
        (0..210).for_each(|_| drop(r.step(4, &other)));
        assert_eq!((r.g.filled[0], *r.g.filled.last().unwrap()), (0.0, 1.0));
    }

    #[test]
    fn the_lowest_number_too_takes_away_what_is_in_anothers_place() {
        let mut r = Run::new();
        // Off our own place and in theirs, whose game has a whole street there.
        r.add(someone(1, Kind::Vehicle, 220.0));
        r.add(someone(2, Kind::Vehicle, 100.0));
        let other = [(9u16, [250.0, 0.0, 10.0])];
        (0..4).for_each(|_| drop(r.step(4, &other)));
        assert!(goes(&r, 1) && !goes(&r, 2));
        assert!(!r.cars.shares([1, 0]) && r.cars.shares([2, 0]));
    }

    #[test]
    fn who_comes_nearer_step_by_step_changes_nothing_that_is_there() {
        let mut r = Run::new();
        (0..12).for_each(|i| r.add(someone(1 + i, Kind::Vehicle, i as f32 * 5.0)));
        for d in (0..60).map(|i| 320.0 - 5.0 * i as f32) {
            drop(r.step(4, &[(2, [d, 0.0, 10.0])]));
            drop(r.step(4, &[(2, [d, 0.0, 10.0])]));
        }
        assert!((0..12).all(|i| r.cars.shares([1 + i, 0])), "all shared before the place was theirs");
        assert!(r.g.emptied.is_empty() && r.g.filled.last() == Some(&0.0), "none goes, none more is made");
    }

    #[test]
    fn a_passengers_street_is_made_by_their_driver() {
        let mut r = Run::new();
        let car = [70, 0];
        r.g.add_vehicle(car, 0x70, AT);
        r.view.cars.push(crate::cars::CarInfo { net: 50, model: None, pose: None, ahead: None, condition: None, paint: None });
        // The other drives, this player with the lower number sits beside.
        r.view.riders.push((9, 50, -1));
        let other = [(9u16, AT)];
        drop(r.step(4, &other));
        assert_ne!(r.g.filled.last(), Some(&0.0), "on foot, the lower number's");
        r.cars.sits_for_test(50, 0);
        drop(r.step(4, &other));
        assert_eq!(r.g.filled.last(), Some(&0.0));
        // And seen from the driver's side.
        let mut r = Run::new();
        drop(r.step(4, &[]));
        r.cars.sits_for_test(50, -1);
        r.view.riders.push((2, 50, 0));
        drop(r.step(4, &[(2, AT)]));
        assert!(r.g.filled.iter().all(|f| *f == 1.0), "all of it ours");
    }

    #[test]
    fn of_two_in_one_spot_one_stays() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Vehicle, 40.0));
        let pose = Some(Pose { pos: [41.0, 0.0, 10.0], ..Pose::default() });
        r.view.cars.push(crate::cars::CarInfo { net: 50, model: None, pose, ahead: pose, condition: None, paint: None });
        r.view.owners.insert(50, 9);
        drop(r.step(4, &[(9, [60.0, 0.0, 10.0])]));
        assert!(!r.cars.shares([1, 0]) && goes(&r, 1), "theirs is known already");
    }

    #[test]
    fn who_goes_away_gives_what_stays_with_the_other() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Vehicle, 20.0));
        r.add(Near { ride: Some(Ride { vehicle: [1, 0], seat: 0 }), ..someone(2, Kind::Person, 20.0) });
        r.add(someone(3, Kind::Person, 15.0));
        let other = [(9u16, [30.0, 0.0, 10.0])];
        (0..8).for_each(|_| drop(r.step(4, &other)));
        r.at = [-160.0, 0.0, 10.0];
        let out: Vec<_> = (0..4).flat_map(|_| r.step(4, &other)).collect();
        let mut given: Vec<u16> = out.iter().filter_map(|o| if let Outgoing::Give { net, to: 9 } = o { Some(*net) } else { None }).collect();
        given.sort_unstable();
        let mut all: Vec<u16> = r.view.owned.iter().copied().collect();
        all.sort_unstable();
        assert_eq!(given, all, "each once, the driver with the vehicle");
        // The server gave them: ours go, the copies of theirs come.
        r.view.owned.clear();
        r.view.mine.clear();
        let nets = given;
        r.view.cars.push(crate::cars::CarInfo { net: r.cars.net_of([1, 0]).unwrap(), model: None, pose: None, ahead: None, condition: None, paint: None });
        let out: Vec<_> = (0..4).flat_map(|_| r.step(4, &other)).collect();
        assert!(r.g.deleted.contains(&[2, 0]) && r.g.deleted.contains(&[3, 0]), "{nets:?}");
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Release { .. })), "{out:?}");
        assert!(r.g.hidden.contains(&([1, 0], true)));
    }

    #[test]
    fn what_is_given_to_this_game_goes_on_in_it() {
        let mut r = Run::new();
        let (car, driver) = (60u16, 61u16);
        let model = Some(Model { model: 0x101, look: 0 });
        r.g.loaded_models.extend([0x101, 0x55]);
        let pose = Some(Pose { pos: [20.0, 0.0, 10.0], vel: [9.0, 0.0, 0.0], ..Pose::default() });
        r.view.cars.push(crate::cars::CarInfo { net: car, model, pose, ahead: pose, condition: None, paint: None });
        r.view.driven.insert(car);
        let other = [(2u16, [30.0, 0.0, 10.0])];
        for _ in 0..40 {
            drop(r.step(4, &other));
            let seat = Some(crate::remotes::Seat { car: r.cars.handle(car), seat: 0 });
            let info = crate::remotes::RemoteInfo {
                net: driver, look: None, manner: Default::default(), pose, seat, way: None, dead: false,
                npc: Some(Model { model: 0x55, look: 0 }), fresh: true,
            };
            r.passers.update(&mut r.g, r.now, &[info]);
        }
        let (v, p) = (r.cars.handle(car).unwrap(), r.passers.get(driver).and_then(|p| p.ped).unwrap());
        // The other goes away; the server gave us both.
        r.view.cars.clear();
        r.view.owned.extend([car, driver]);
        r.g.street.push(Near { handle: v, ..someone(v[0] as u32, Kind::Vehicle, 20.0) });
        r.g.street.push(Near { handle: p, ride: Some(Ride { vehicle: v, seat: 0 }), ..someone(p[0] as u32, Kind::Person, 20.0) });
        let out: Vec<_> = (0..12).flat_map(|_| r.step(4, &other)).collect();
        assert!(r.g.log.contains(&format!("real {p:?} true None")), "{:?}", r.g.log);
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Release { .. } | Outgoing::Claim { .. })), "{out:?}");
        assert!(out.iter().any(|o| matches!(o, Outgoing::NodeOf { net, node: NODE_VEHICLE, data } if *net == driver && *data == seventh_proto::vehicle(car, 0))));
        assert!(out.iter().any(|o| matches!(o, Outgoing::MoveOf { net, .. } if *net == car)));
        assert!(r.g.let_go.contains(&v) && !r.g.deleted.contains(&v) && !r.g.deleted.contains(&p));
    }

    #[test]
    fn a_street_car_someone_takes_is_theirs_and_its_driver_gets_out() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Vehicle, 20.0));
        let other = [(9u16, [22.0, 0.0, 10.0])];
        (0..6).for_each(|_| drop(r.step(4, &other)));
        let net = r.cars.net_of([1, 0]).unwrap();
        r.g.seated.insert([2, 0], ([1, 0], -1));
        r.view.owned.remove(&net);
        let pose = Some(Pose { pos: [20.0, 0.0, 10.0], ..Pose::default() });
        r.view.cars.push(crate::cars::CarInfo { net, model: Some(Model { model: 0x101, look: 0 }), pose, ahead: pose, condition: None, paint: None });
        r.view.riders.push((9, net, -1));
        let out: Vec<_> = (0..6).flat_map(|_| r.step(4, &other)).collect();
        assert!(r.g.log.contains(&format!("get out {:?}", [2u64, 0])));
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Claim { .. } | Outgoing::Release { .. })), "{out:?}");
        assert_eq!(r.cars.handle(net), Some([1, 0]), "the same car here");
    }

    #[test]
    fn a_street_car_the_player_takes_stays_shared_as_theirs() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Vehicle, 3.0));
        let other = [(9u16, [22.0, 0.0, 10.0])];
        (0..6).for_each(|_| drop(r.step(4, &other)));
        let net = r.cars.net_of([1, 0]).unwrap();
        r.g.seated.insert(ME, ([1, 0], -1));
        let out: Vec<_> = (0..6).flat_map(|_| r.step(4, &other)).collect();
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Claim { .. } | Outgoing::Release { .. })), "{out:?}");
        // Also when the other player is gone.
        let out: Vec<_> = (0..6).flat_map(|_| r.step(4, &[])).collect();
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Release { .. })), "{out:?}");
        assert_eq!(r.cars.net_of([1, 0]), Some(net));
    }
}
