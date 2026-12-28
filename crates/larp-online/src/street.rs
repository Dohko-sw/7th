//! The same people and traffic for the players who are near each other. Of them, the game of the one
//! with the lowest number makes the street ([`crate::crowd::Areas`]): it shares what the others are
//! near of; their games make none there, take their own away and show the shared ones, the vehicles
//! through [`crate::cars`] and the people through [`crate::remotes`]. Alone, a player's street is
//! the game's own and nothing is sent.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use seventh_proto::{ENTITY_PED, Model, NODE_HEALTH, NODE_MODEL, NODE_VEHICLE, Pose};

use crate::cars::{Cars, View};
use crate::crowd::{Areas, Kind, Near, SLACK_M};
use crate::natives::{Entity, Game, pose_flags};
use crate::net::Outgoing;

/// How far around a player the street is theirs to make.
pub const RADIUS_M: f32 = 150.0;
/// Shared at once, the player's own vehicles aside; the server takes 72 of a player.
const CARS_MOST: usize = 28;
const PEOPLE_MOST: usize = 36;
const CHOOSE_EVERY_MS: u64 = 300;
const EMPTY_EVERY_MS: u64 = 250;
/// New ones in one choice: the server takes so many claims a second.
pub const NEW_AT_ONCE: usize = 4;
const WALKS_EVERY_MS: u64 = 120;
const STANDS_EVERY_MS: u64 = 1_000;
const CLAIM_AGAIN_MS: u64 = 5_000;
/// Nothing of the other game's street for this long: ours is made again.
const NONE_CAME_MS: u64 = 20_000;
/// The claims for people are numbered from here, those for vehicles from 1.
const LOCALS: u16 = 0x8000;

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

#[derive(Debug)]
pub struct Street {
    areas: Areas,
    /// By the engine's id: a handle may come again for another.
    people: BTreeMap<u32, Shared>,
    session: u32,
    next_local: u16,
    choose_at: u64,
    empty_at: u64,
    /// Our own game was told to make fewer, at some time in this world.
    touched: bool,
    /// The others' street is here, and ours gone, since they last showed any of it.
    theirs_at: Option<u64>,
    last_car: Option<Entity>,
    said: Option<bool>,
}

impl Default for Street {
    fn default() -> Self {
        Street {
            areas: Areas::new(RADIUS_M),
            people: BTreeMap::new(),
            session: 0,
            next_local: LOCALS,
            choose_at: 0,
            empty_at: 0,
            touched: false,
            theirs_at: None,
            last_car: None,
            said: None,
        }
    }
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

impl Street {
    pub fn shared(&self) -> usize {
        self.people.len()
    }

    /// Out of the world: the game's own street again.
    pub fn clear(&mut self, g: &mut impl Game) {
        self.people.clear();
        self.areas.step(&[]);
        self.theirs_at = None;
        self.fill(g, 1.0);
        self.touched = false;
    }

    fn fill(&mut self, g: &mut impl Game, share: f32) {
        // Every frame from the first time on: fewer is asked for a frame at a time, and what was
        // told to go is looked after there.
        self.touched |= share < 1.0;
        if self.touched {
            g.fill_streets(share);
        }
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
        passers: usize,
        view: &View,
        cars: &mut Cars,
        out: &mut Vec<Outgoing>,
    ) {
        if self.session != view.session {
            self.session = view.session;
            self.people.clear();
        }
        cars.renew(now, view, out);
        self.answers(now, view, out);
        cars.people.clear();
        cars.people.extend(self.people.values().filter_map(|p| p.net));

        let on = !OFF.load(Ordering::Relaxed);
        let mut all: Vec<(u32, [f32; 3])> = vec![(me.0 as u32, me.1)];
        // Too far to have anything in common.
        let reach = (3.0 * RADIUS_M).powi(2);
        all.extend(others.iter().filter(|o| on && d2(o.1, me.1) <= reach).map(|o| (o.0 as u32, o.1)));
        self.areas.step(&all);
        let me = (me.0 as u32, me.1);

        // Not before theirs are here, nor for long when none come (they may not share).
        let (here, there) = (passers + cars.shown(), view.passers + view.cars.len());
        if view.passers > 0 && 2 * here >= there {
            self.theirs_at = Some(now);
        }
        self.theirs_at = self.theirs_at.filter(|&t| now.saturating_sub(t) < NONE_CAME_MS);
        self.make_room(g, now, ped, me, cars);
        if self.choose_at <= now {
            self.choose_at = now + CHOOSE_EVERY_MS;
            self.choose(g, now, me, &all[1..], cars, out);
        }
        self.send(g, now, out);
    }

    /// Where another's game makes the street, ours goes.
    fn make_room(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: (u32, [f32; 3]), cars: &Cars) {
        let around = self.theirs_at.is_some() && self.areas.surrounded(me.0);
        if self.said != Some(around) {
            self.said = Some(around);
            tracing::info!("online: the street here is {}", if around { "made by another player's game" } else { "this game's" });
        }
        let near = |a: &&(u32, [f32; 3])| a.0 < me.0 && d2(a.1, me.1) <= (2.0 * RADIUS_M).powi(2);
        let part = self.theirs_at.is_some() && self.areas.areas().iter().any(|a| near(&a));
        self.fill(g, if around { 0.0 } else if part { 0.5 } else { 1.0 });
        if self.empty_at > now || !part {
            return;
        }
        self.empty_at = now + EMPTY_EVERY_MS;
        let theirs: Vec<[f32; 3]> = self.areas.areas().iter().filter(near).map(|a| a.1).collect();
        // The police after the player are the game's own too: not while they are.
        if g.facts(ped).stars > 0 {
            return;
        }
        let riding = g.vehicle_of(ped);
        self.last_car = riding.or(self.last_car);
        let mut keep: Vec<Entity> = [self.last_car, g.boarding(ped).and_then(|v| v.0)].into_iter().flatten().collect();
        keep.extend(self.people.values().map(|p| p.ped).chain(cars.street()));
        if around {
            g.empty_streets(me.1, 2.0 * RADIUS_M, &keep);
        } else {
            theirs.iter().for_each(|&at| g.empty_streets(at, RADIUS_M, &keep));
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

    /// Which of ours the others are shown.
    fn choose(&mut self, g: &mut impl Game, now: u64, me: (u32, [f32; 3]), others: &[(u32, [f32; 3])], cars: &mut Cars, out: &mut Vec<Outgoing>) {
        let near = match others {
            [] => Some(Vec::new()),
            _ => g.streets(me.1, RADIUS_M + SLACK_M),
        };
        // It cannot be told now: as it was.
        let Some(near) = near else { return };
        // The nearest to another player first, those shared already before new ones.
        let rank = |n: &Near, shared: bool| {
            let mine = self.areas.owner(n.pos).map_or(shared, |o| o == me.0);
            let d = others.iter().map(|o| d2(o.1, n.pos)).fold(f32::MAX, f32::min);
            let most = RADIUS_M + if shared { SLACK_M } else { 0.0 };
            (mine && d <= most * most).then_some(if shared { 0.5 * d } else { d })
        };
        let first = |mut v: Vec<(f32, Near)>, most: usize| {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v.truncate(most);
            v.into_iter().map(|n| n.1).collect::<Vec<_>>()
        };
        let vehicles = near.iter().filter(|n| n.kind == Kind::Vehicle && !n.train && !n.mission && !cars.has(n.handle)).filter_map(|n| {
            let shared = cars.shares(n.handle);
            (shared || !n.dead).then(|| rank(n, shared)).flatten().map(|d| (d, *n))
        });
        let vehicles = first(vehicles.collect(), CARS_MOST);
        cars.share(g, now, &vehicles, out);

        let people = near.iter().filter(|n| n.kind == Kind::Person && !n.player && !n.mission).filter_map(|n| {
            let shared = self.people.contains_key(&n.id);
            // In a vehicle that is not shared they would stand in the road.
            let seated = n.ride.is_none_or(|r| cars.shares(r.vehicle));
            (seated && (shared || !n.dead)).then(|| rank(n, shared)).flatten().map(|d| (d, *n))
        });
        let people = first(people.collect(), PEOPLE_MOST);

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
            let pose = Pose { pos, heading, vel, flags: pose_flags(g.gait(p.ped)), rot: [0.0; 2] };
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
    }

    impl Run {
        fn new() -> Run {
            Run { g: FakeGame::in_world(), s: Street::default(), cars: Cars::default(), view: View { session: 1, ..View::default() }, now: 0, nets: 100 }
        }

        fn add(&mut self, n: Near) {
            self.g.add_vehicle(n.handle, n.model, n.pos);
            self.g.street.push(n);
        }

        /// One frame, the claims answered at once.
        fn step(&mut self, me: u16, others: &[(u16, [f32; 3])]) -> Vec<Outgoing> {
            self.now += 100;
            let mut out = Vec::new();
            self.s.step(&mut self.g, self.now, ME, (me, AT), others, self.view.passers, &self.view, &mut self.cars, &mut out);
            self.cars.update(&mut self.g, self.now, ME, AT, &self.view, &mut out);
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
        assert!(r.g.filled.is_empty() && r.g.emptied.is_empty());
    }

    #[test]
    fn the_lowest_number_shares_its_street_with_who_sits_where() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Vehicle, 20.0));
        let driver = Near { ride: Some(Ride { vehicle: [1, 0], seat: -1 }), ..someone(2, Kind::Person, 20.0) };
        r.add(driver);
        r.add(someone(3, Kind::Person, 8.0));
        // Not ours to share: a script's, a player, a dead person, one nobody else is near of.
        r.add(Near { mission: true, ..someone(4, Kind::Person, 9.0) });
        r.add(Near { player: true, ..someone(5, Kind::Person, 9.0) });
        r.add(Near { dead: true, ..someone(6, Kind::Person, 9.0) });
        r.add(someone(7, Kind::Person, -148.0));
        let other = [(9u16, [30.0, 0.0, 10.0])];
        let out: Vec<_> = (0..12).flat_map(|_| r.step(4, &other)).collect();
        assert_eq!(out.iter().filter(|o| matches!(o, Outgoing::Claim { .. })).count(), 3, "{out:?}");
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Release { .. })), "{out:?}");
        let car = r.cars.net_of([1, 0]).unwrap();
        assert!(out.iter().any(|o| matches!(o, Outgoing::NodeOf { node: NODE_VEHICLE, data, .. } if *data == seventh_proto::vehicle(car, -1))));
        assert!(out.iter().any(|o| matches!(o, Outgoing::MoveOf { net, .. } if *net == car)));
        assert!(r.g.emptied.is_empty() && r.g.filled.is_empty(), "this game goes on making them");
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
    fn the_other_game_makes_room_but_not_for_the_police() {
        let mut r = Run::new();
        r.add(someone(1, Kind::Person, 5.0));
        let other = [(2u16, [10.0, 0.0, 10.0])];
        // Not before the other's people are here.
        (0..5).for_each(|_| drop(r.step(4, &other)));
        assert!(r.g.filled.is_empty() && r.g.emptied.is_empty());
        r.view.passers = 6;
        r.g.facts.stars = 2;
        let out: Vec<_> = (0..5).flat_map(|_| r.step(4, &other)).collect();
        assert!(!out.iter().any(|o| matches!(o, Outgoing::Claim { .. })), "{out:?}");
        assert!(r.g.filled.iter().all(|f| *f == 0.0) && r.g.filled.len() == 5 && r.g.emptied.is_empty());
        r.g.facts.stars = 0;
        r.g.getting_in = Some((Some([1, 0]), -1));
        (0..5).for_each(|_| drop(r.step(4, &other)));
        assert_eq!(r.g.emptied.last(), Some(&(AT, 2.0 * RADIUS_M, vec![[1, 0]])));
        // Alone again: its own street is back, once.
        r.g.filled.clear();
        (0..5).for_each(|_| drop(r.step(4, &[])));
        assert_eq!(r.g.filled, [1.0; 5]);
        // And when the other shares none any more.
        (r.view.passers, r.now) = (0, r.now + 1000);
        r.g.filled.clear();
        (0..210).for_each(|_| drop(r.step(4, &other)));
        assert_eq!((r.g.filled[0], *r.g.filled.last().unwrap()), (0.0, 1.0));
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
        r.view.cars.push(crate::cars::CarInfo { net, model: Some(Model { model: 0x101, look: 0 }), pose, ahead: pose, condition: None });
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
