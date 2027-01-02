//! The deliveries of loot, in the game of who has a part in one (`seventh_house::haul`; the rules
//! are the server's, `online/server/src/core/haul.rs`). The server says what the player is to do
//! ([`Now`]), what the map shows ([`Sign`]) and which truck this game is to make ([`Build`]). From
//! it come the way on the map, the circle of the drop point, the bags on the ground and the key
//! that takes from them; the picture is [`crate::haul_paint`]'s, trailers are [`crate::tow`]'s.
//!
//! A rented truck comes on a road: where the game's own traffic was seen to drive straight on, or,
//! with none about, in front of the player, once they stand where there is room.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use seventh_house::haul::{self, Build, Made, Now, Pick, Sight, Sign, Step, ASKS, BUILD, DROP_M, NOW, PICK_M, SIGNS};
use seventh_house::loot::KG;
use seventh_proto::phone::{Call, Says};

use crate::atlas::{Kind, Mark};
use crate::cars::Cars;
use crate::cash::{Cash, Money};
use crate::crowd::{self, Near};
use crate::engine::PedTask;
use crate::natives::{Entity, Game};
use crate::net::{Outgoing, Shared};
use crate::rings::{self, By};
use crate::shops::tell_player;
use crate::tow::{Tow, HOOK_M};

/// How many numbers the game's own questions have.
const COUNT: u32 = 0x1000;
/// The builds kept for the tick to see.
const KEPT: usize = 4;
/// The key is held this long for one bag.
pub(crate) const HOLD_MS: u64 = 900;
/// As in `homes/garage.rs`.
const NEW_MS: u64 = 1_800;
const MAKES_MS: u64 = 25_000;
const OVER_GROUND_M: f32 = 0.7;
/// Hooking the trailer on is tried this often, for so long.
const HOOK_MS: u64 = 700;
const HOOKS_MS: u64 = 12_000;
/// The server gives both their numbers within this.
const KNOWN_MS: u64 = 25_000;
/// From the middle of the truck to that of its trailer, and to both their ends.
const APART_M: f32 = 9.5;
const NOSE_M: f32 = 5.0;
const TAIL_M: f32 = 8.5;
/// The traffic is looked at this often, this far around.
const TRAFFIC_MS: u64 = 500;
const TRAFFIC_M: f32 = 160.0;
/// How many of its last places are kept of each vehicle.
const TRAIL: usize = 14;
/// A way driven straight: so long, and nowhere further aside.
const STRAIGHT_M: f32 = 22.0;
const ASIDE_M: f32 = 1.0;
/// Nothing may stand this near to where the truck comes, and how far from the door and the player
/// that is.
const ROOM_M: f32 = 3.5;
const DOOR_M: f32 = 140.0;
const PLAYER_M: f32 = 12.0;
/// With no traffic for so long the player is asked to go where there is room.
const ASK_MS: u64 = 12_000;
/// Ground that goes up or down more than this from end to end is no place for it.
const LEVEL_M: f32 = 1.2;
/// The way on the map is laid anew when what it leads to went this far, and not more often.
const WENT_M: f32 = 60.0;
const WAY_MS: u64 = 8_000;
/// Bags on the ground are made when this near, one for so much of the load, and no more than these.
const BAGS_M: f32 = 90.0;
const BAG_G: i64 = 100 * KG;
const BAGS: i64 = 6;

/// What the server said.
#[derive(Clone, Debug, Default)]
pub struct Told {
    pub now: Option<(Now, u64)>,
    pub signs: Vec<Sign>,
    /// Numbered, for the tick to take each once.
    builds: Vec<(u32, Build)>,
    built: u32,
    /// For the line of the panel: where one may send from, or that one is under way.
    pub line: Option<String>,
}

/// What the server says by itself, or answers, about a delivery; false: it is about something else.
pub(crate) fn hear(t: &mut Told, says: &Says, now: u64) -> bool {
    match says.number {
        NOW => t.now = serde_json::from_str::<Option<Now>>(&says.body).ok().flatten().map(|n| (n, now)),
        SIGNS => t.signs = serde_json::from_str(&says.body).unwrap_or_default(),
        BUILD => {
            if let Ok(b) = serde_json::from_str(&says.body) {
                t.built += 1;
                t.builds.push((t.built, b));
                let over = t.builds.len().saturating_sub(KEPT);
                t.builds.drain(..over);
            }
        }
        n if (ASKS..ASKS + COUNT).contains(&n) => {
            if !says.ok {
                // A sentence for the player, or nothing they can do anything about.
                if let Some(why) = says.body.strip_prefix(seventh_house::heist::NO).filter(|w| !w.is_empty()) {
                    tell_player(why);
                }
            } else if let Ok(s) = serde_json::from_str::<Sight>(&says.body) {
                t.line = line(&s);
            }
        }
        _ => return false,
    }
    true
}

/// What the panel says on the right of its line.
fn line(s: &Sight) -> Option<String> {
    let from = |s: &haul::Store| (!s.kinds.is_empty()).then(|| format!("{} kg à {}", s.kinds.iter().map(|k| k.grams * i64::from(k.n)).sum::<i64>() / KG, s.name));
    let bag = || (!s.bag.is_empty()).then(|| format!("{} kg dans ton sac", (s.bag.iter().map(|k| k.grams * i64::from(k.n)).sum::<i64>() / KG).max(1)));
    s.on.as_ref().map(|_| "En cours".into()).or_else(|| s.store.as_ref().and_then(from)).or_else(bag)
}

/// The key that takes from a heap, between the tick and the keys.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hand {
    pub(crate) offer: bool,
    pub(crate) key: u8,
    pub(crate) since: Option<u64>,
    held: bool,
    took: bool,
}

impl Hand {
    const fn new() -> Hand {
        Hand { offer: false, key: b'E', since: None, held: true, took: false }
    }

    /// One look at the key; whether it is ours now.
    pub(crate) fn act(&mut self, held: bool, key: u8, may: bool, now: u64) -> bool {
        let pressed = !std::mem::replace(&mut self.held, held) && held;
        self.key = key;
        if !self.offer || !may || !held {
            self.since = None;
            return self.offer && may;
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

/// A place and where it points, in radians.
type Stand = [f32; 4];

/// One of the two vehicles being made.
#[derive(Debug, Clone, Copy, Default)]
struct Part {
    model: u64,
    at: Stand,
    ticket: Option<u32>,
    car: Option<(Entity, u64)>,
}

#[derive(Debug)]
enum Rig {
    /// No room was found yet.
    Seeks { since: u64, asked: bool },
    Makes { since: u64, parts: Vec<Part> },
    /// Both stand there: the trailer last, behind the truck if there is one.
    Hooks { since: u64, tried: u64, cars: Vec<Entity> },
}

/// Where the traffic goes.
#[derive(Debug, Default)]
struct Traffic {
    at: u64,
    trails: BTreeMap<u32, Vec<[f32; 3]>>,
}

/// The way the map shows, and the player's own from before.
#[derive(Debug)]
struct Way {
    before: Option<[f32; 2]>,
    to: [f32; 3],
    at: u64,
}

#[derive(Debug, Default)]
pub struct Haul {
    seen: u32,
    rig: Option<(Build, Rig)>,
    traffic: Traffic,
    count: u32,
    way: Option<Way>,
    cash: Cash,
    /// The heaps near enough, and the height of their ground once it is known.
    heaps: BTreeMap<i64, [f32; 3]>,
    signs: Vec<Sign>,
    panel: bool,
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

/// From a stand, `m` ahead of it.
fn ahead(s: Stand, m: f32) -> [f32; 3] {
    let (sin, cos) = s[3].sin_cos();
    [s[0] - sin * m, s[1] + cos * m, s[2]]
}

/// How far `p` is from the line between two places, on the ground.
fn aside(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-3)).clamp(0.0, 1.0);
    (p[0] - a[0] - dx * t).hypot(p[1] - a[1] - dy * t)
}

/// Whether nothing stands where a truck at `truck` and its trailer go.
fn is_free(near: &[Near], truck: Stand, but: Option<u32>) -> bool {
    let (nose, tail) = (ahead(truck, NOSE_M), ahead(truck, -APART_M - TAIL_M));
    !near.iter().any(|n| n.kind == crowd::Kind::Vehicle && Some(n.id) != but && (n.pos[2] - truck[2]).abs() < 5.0 && aside(n.pos, nose, tail) < ROOM_M)
}

/// The end of a way driven straight for long enough, and where it leads.
fn lane(trail: &[[f32; 3]]) -> Option<Stand> {
    let (&to, rest) = trail.split_last()?;
    for (i, &from) in rest.iter().enumerate().rev() {
        if rest[i..].iter().any(|p| aside(*p, from, to) > ASIDE_M) {
            return None;
        }
        let long = (to[0] - from[0]).hypot(to[1] - from[1]);
        if long >= STRAIGHT_M {
            let heading = (from[0] - to[0]).atan2(to[1] - from[1]);
            return ((to[2] - from[2]).abs() <= LEVEL_M).then_some([to[0], to[1], to[2], heading]);
        }
    }
    None
}

impl Traffic {
    /// One look around the player: where a truck may come.
    fn look(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], door: [f32; 3]) -> Option<Stand> {
        if now.saturating_sub(self.at) < TRAFFIC_MS {
            return None;
        }
        self.at = now;
        let near = g.streets(me, TRAFFIC_M)?;
        let drives = |n: &&Near| n.kind == crowd::Kind::Vehicle && !(n.mission || n.player || n.dead || n.train);
        self.trails.retain(|id, _| near.iter().any(|n| n.id == *id));
        let mut best: Option<(f32, Stand)> = None;
        for n in near.iter().filter(drives) {
            let t = self.trails.entry(n.id).or_default();
            match t.last().map(|p| far(*p, n.pos)) {
                Some(m) if m < 0.5 => continue,
                // Another by the same number, or no way that was seen.
                Some(m) if m > 30.0 => t.clear(),
                _ => {}
            }
            t.push(n.pos);
            if t.len() > TRAIL {
                t.remove(0);
            }
            let Some(s) = lane(t) else { continue };
            let (from_me, from_door) = (far(n.pos, me), far(n.pos, door));
            if from_me >= PLAYER_M + APART_M && from_door <= DOOR_M && is_free(&near, s, Some(n.id)) && best.is_none_or(|b| from_me < b.0) {
                best = Some((from_me, s));
            }
        }
        best.map(|b| b.1)
    }
}

/// In front of the player, when it is level and nothing stands there.
fn before_me(g: &mut impl Game, me: [f32; 3], heading: f32, door: [f32; 3]) -> Option<Stand> {
    let from = [me[0], me[1], me[2], heading];
    let truck = PLAYER_M + TAIL_M + APART_M;
    let mut s = [0.0; 4];
    for m in [PLAYER_M, PLAYER_M + 8.0, truck - 6.0, truck, truck + NOSE_M] {
        let p = ahead(from, m);
        let z = g.ground([p[0], p[1], me[2] + 1.0]).filter(|z| (z - (me[2] - 1.0)).abs() <= LEVEL_M)?;
        if m == truck {
            s = [p[0], p[1], z, heading];
        }
    }
    let eye = [me[0], me[1], me[2] + 0.5];
    let end = ahead([eye[0], eye[1], eye[2], heading], truck + NOSE_M);
    let near = g.streets(me, TRAFFIC_M)?;
    (far([s[0], s[1], s[2]], door) <= DOOR_M && g.sees(eye, end).unwrap_or(true) && is_free(&near, s, None)).then_some(s)
}

/// The parts of what is to be made, with the truck's place.
fn parts(b: &Build, truck: Stand) -> Vec<Part> {
    let behind = ahead(truck, -APART_M);
    let all = [(b.truck, truck), (b.trailer, [behind[0], behind[1], behind[2], truck[3]])];
    all.into_iter().filter_map(|(model, at)| Some(Part { model: model?, at, ..Part::default() })).collect()
}

impl Haul {
    /// The world is loaded anew: nothing of it is there any more.
    pub fn world_gone(&mut self) {
        (self.rig, self.traffic) = (None, Traffic::default());
        self.cash.world_gone();
        self.heaps.clear();
    }

    /// The server is gone, and every delivery with it.
    pub(crate) fn lost(&mut self, g: &mut impl Game, now: u64) {
        if self.rig.is_some() || self.way.is_some() || !self.signs.is_empty() || self.seen != 0 {
            self.drop_rig(g);
            self.lead(g, now, None);
            self.cash.set(now, Vec::new());
            self.heaps.clear();
            self.signs.clear();
            self.seen = 0;
            rings::set(By::Haul, &[]);
            crate::atlas::set_hauls(Vec::new());
            *hand() = Hand::new();
        }
    }

    fn call(&mut self, route: &str, body: String) -> Outgoing {
        self.count = (self.count + 1) % COUNT;
        Outgoing::Call(Call { number: ASKS + self.count, route: route.into(), body })
    }

    /// Each frame in the world. `busy`: in a game of the activities, where nothing of it shows.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, dead: bool, busy: bool, net: &Shared, cars: &mut Cars, tow: &mut Tow, out: &mut Vec<Outgoing>) {
        let told = &net.haul;
        let me = g.coords(ped);
        // The panel has a line for it, when there is something to send.
        let open = crate::hub::is_open();
        if open && !std::mem::replace(&mut self.panel, open) {
            out.push(self.call(haul::GET, "null".into()));
        }
        self.panel = open;
        if let Some((n, b)) = told.builds.iter().find(|b| b.0 > self.seen) {
            self.seen = *n;
            if self.rig.as_ref().is_none_or(|r| r.0.lot != b.lot) {
                self.drop_rig(g);
                tracing::info!("online: delivery {}: a truck is to be made here", b.lot);
                self.begin(g, now, ped, b, cars);
            }
        }
        if let (Some(me), Some(rig)) = (me, self.rig.take()) {
            self.rig = self.make(g, now, ped, me, rig, cars, tow, out);
        }
        let step = told.now.as_ref().filter(|_| !busy).map(|t| &t.0);
        let to = step.filter(|n| matches!(n.step, Step::Board | Step::Drive | Step::Drop | Step::Follow | Step::Fetch)).and_then(|n| n.at);
        self.lead(g, now, to);
        let drop = step.filter(|n| matches!(n.step, Step::Drive | Step::Drop)).and_then(|n| n.at);
        rings::set(By::Haul, &drop.map(|at| (at, DROP_M)).into_iter().collect::<Vec<_>>());
        self.show(g, now, me, busy, told);
        let heap = me.filter(|_| !dead && !busy && g.vehicle_of(ped).is_none()).and_then(|me| {
            let by = self.heaps.iter().map(|(lot, at)| (far(*at, me), *lot)).min_by(|a, b| a.0.total_cmp(&b.0));
            by.filter(|b| b.0 <= PICK_M).map(|b| b.1)
        });
        let took = {
            let mut hand = hand();
            hand.offer = heap.is_some();
            std::mem::take(&mut hand.took)
        };
        if let (Some(lot), true) = (heap, took) {
            let body = serde_json::to_string(&Pick { lot }).unwrap_or_default();
            out.push(self.call(haul::PICK, body));
        }
    }

    /// The way to it on the map, and the player's own again afterwards.
    fn lead(&mut self, g: &mut impl Game, now: u64, to: Option<[f32; 3]>) {
        match (to, &mut self.way) {
            (Some(to), None) => {
                self.way = Some(Way { before: g.waypoint(), to, at: now });
                g.set_waypoint([to[0], to[1]]);
            }
            (Some(to), Some(w)) if far(w.to, to) > WENT_M && now.saturating_sub(w.at) >= WAY_MS => {
                (w.to, w.at) = (to, now);
                g.set_waypoint([to[0], to[1]]);
            }
            (None, Some(w)) => {
                // One they put there themselves meanwhile stays.
                let ours = g.waypoint().is_none_or(|p| (p[0] - w.to[0]).hypot(p[1] - w.to[1]) < 5.0);
                match w.before.filter(|_| ours) {
                    Some(at) => g.set_waypoint(at),
                    None if ours => g.clear_waypoint(),
                    None => {}
                }
                self.way = None;
            }
            _ => {}
        }
    }

    /// What the map shows, and the bags on the ground.
    fn show(&mut self, g: &mut impl Game, now: u64, me: Option<[f32; 3]>, busy: bool, told: &Told) {
        let signs: &[Sign] = if busy { &[] } else { &told.signs };
        if self.signs != signs {
            self.signs = signs.to_vec();
            let mark = |s: &Sign| {
                let (kind, text) = match (s.heap, s.own) {
                    (Some(g), _) => (Kind::Heap, format!("Butin au sol : {} kg", (g / KG).max(1))),
                    (None, true) => (Kind::Convoy, "Ta livraison".into()),
                    (None, false) => (Kind::Convoy, "Livraison, vue ici".into()),
                };
                Mark { id: s.id, sign: (kind, s.at, text) }
            };
            crate::atlas::set_hauls(signs.iter().map(mark).collect());
        }
        let Some(me) = me else { return };
        let near = |s: &&Sign| s.heap.is_some() && far(s.at, me) <= BAGS_M;
        self.heaps.retain(|lot, _| signs.iter().filter(near).any(|s| s.id == *lot));
        for s in signs.iter().filter(near) {
            if !self.heaps.contains_key(&s.id)
                && let Some(z) = g.ground([s.at[0], s.at[1], s.at[2] + 1.0])
            {
                self.heaps.insert(s.id, [s.at[0], s.at[1], z]);
            }
        }
        let bags = signs.iter().filter_map(|s| {
            let (at, n) = (*self.heaps.get(&s.id)?, (s.heap? + BAG_G - 1) / BAG_G);
            Some((0..n.clamp(1, BAGS)).map(move |i| {
                let (sin, cos) = (i as f32 * 2.4).sin_cos();
                let r = if i == 0 { 0.0 } else { 0.55 + 0.12 * i as f32 };
                Money::Bag([at[0] + r * cos, at[1] + r * sin, at[2]])
            }))
        });
        let bags: Vec<Money> = bags.flatten().collect();
        self.cash.set(now, bags);
        self.cash.step(g, now);
    }

    // ---- the truck -----------------------------------------------------------------------------

    fn drop_rig(&mut self, g: &mut impl Game) {
        let made = match self.rig.take() {
            Some((_, Rig::Makes { parts, .. })) => parts.into_iter().filter_map(|p| p.car.map(|c| c.0)).collect(),
            Some((_, Rig::Hooks { cars, .. })) => cars,
            _ => Vec::new(),
        };
        for car in made {
            g.delete_vehicle(car);
        }
    }

    fn begin(&mut self, g: &mut impl Game, now: u64, ped: Entity, b: &Build, cars: &mut Cars) {
        let rig = if b.road {
            self.traffic = Traffic::default();
            Rig::Seeks { since: now, asked: false }
        } else if let Some(both) = self.still_has(g, ped, b) {
            // The server forgot it, this game did not.
            cars.keeps.extend(&both);
            Rig::Hooks { since: now, tried: 0, cars: both }
        } else {
            let truck = ahead(b.at, APART_M);
            Rig::Makes { since: now, parts: parts(b, [truck[0], truck[1], truck[2], b.at[3]]) }
        };
        self.rig = Some((b.clone(), rig));
    }

    /// The truck the player drives with such a trailer behind it.
    fn still_has(&self, g: &mut impl Game, ped: Entity, b: &Build) -> Option<Vec<Entity>> {
        let truck = g.vehicle_of(ped)?;
        let trailer = g.trailer_of(truck)?;
        (b.trailer.is_some() && g.model_of(trailer) == b.trailer).then(|| vec![truck, trailer])
    }

    #[allow(clippy::too_many_arguments)]
    fn make(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: [f32; 3], (b, rig): (Build, Rig), cars: &mut Cars, tow: &mut Tow, out: &mut Vec<Outgoing>) -> Option<(Build, Rig)> {
        let rig = match rig {
            Rig::Seeks { since, mut asked } => {
                let door = [b.at[0], b.at[1], b.at[2]];
                let mut at = self.traffic.look(g, now, me, door);
                // Only when it was just looked at: not each frame.
                if at.is_none() && asked && self.traffic.at == now && g.vehicle_of(ped).is_none() {
                    at = g.rotation(ped).and_then(|r| before_me(g, me, r[2], door));
                }
                if !asked && now.saturating_sub(since) >= ASK_MS {
                    asked = true;
                    tell_player("Va sur une route dégagée, tout près : ton camion se garera devant toi.");
                }
                match at {
                    Some(at) => {
                        tracing::info!("online: delivery {}: its truck comes at {:.0?}", b.lot, at);
                        Rig::Makes { since: now, parts: parts(&b, at) }
                    }
                    None => Rig::Seeks { since, asked },
                }
            }
            Rig::Makes { since, mut parts } => {
                let mut failed = now.saturating_sub(since) >= MAKES_MS;
                for p in &mut parts {
                    if p.car.is_some() {
                        continue;
                    }
                    let Some(ticket) = p.ticket else {
                        if g.request_model(p.model) {
                            p.ticket = g.start_vehicle(p.model, [p.at[0], p.at[1], p.at[2] + OVER_GROUND_M], p.at[3]);
                            failed |= p.ticket.is_none();
                        }
                        // One after the other.
                        break;
                    };
                    match g.poll_ped(ticket) {
                        PedTask::Waiting => break,
                        PedTask::Refused => failed = true,
                        PedTask::Done(car) => {
                            g.keep_vehicle(car, false);
                            g.hide_vehicle(car, true);
                            g.set_rotation(car, [0.0, 0.0, p.at[3]]);
                            p.car = Some((car, now));
                        }
                    }
                }
                if failed {
                    tracing::warn!("online: delivery {}: its truck was not made", b.lot);
                    tell_player("Le camion n'a pas pu venir. Un autre arrive.");
                    self.rig = Some((b, Rig::Makes { since, parts }));
                    self.drop_rig(g);
                    return None;
                }
                let ready = parts.iter().all(|p| p.car.is_some_and(|c| now >= c.1 + NEW_MS));
                // Nor on top of someone who drives by.
                let free = ready && parts.iter().all(|p| !self.in_the_way(g, p, &parts));
                if free {
                    let all: Vec<Entity> = parts.iter().filter_map(|p| p.car.map(|c| c.0)).collect();
                    for &car in &all {
                        g.hide_vehicle(car, false);
                        g.upright(car);
                        cars.keeps.insert(car);
                        cars.own(g, now, car, out);
                    }
                    Rig::Hooks { since: now, tried: 0, cars: all }
                } else {
                    Rig::Makes { since, parts }
                }
            }
            Rig::Hooks { since, mut tried, cars: all } => {
                let trailer = all.last().copied()?;
                let truck = all.first().copied().filter(|t| *t != trailer);
                let hangs = truck.is_none_or(|t| g.trailer_of(t) == Some(trailer));
                let waited = now.saturating_sub(since);
                if let (Some(t), false) = (truck, hangs)
                    && now.saturating_sub(tried) >= HOOK_MS
                    && waited < HOOKS_MS
                {
                    tried = now;
                    g.hitch(t, trailer, HOOK_M);
                }
                let of = |car: Entity| cars.net_of(car);
                let known = of(trailer).is_some() && truck.is_none_or(|t| of(t).is_some());
                if known && (hangs || waited >= HOOKS_MS) {
                    let made = Made { lot: b.lot, truck: truck.and_then(of), trailer: of(trailer) };
                    if let (Some(truck), Some(trailer), true) = (made.truck, made.trailer, hangs) {
                        tow.say(truck, trailer, out);
                    }
                    tracing::info!("online: delivery {}: its truck is here, the trailer {}", b.lot, if hangs { "behind it" } else { "beside it" });
                    let body = serde_json::to_string(&made).unwrap_or_default();
                    out.push(self.call(haul::MADE, body));
                    return None;
                }
                if waited >= KNOWN_MS {
                    tracing::warn!("online: delivery {}: its truck has no number", b.lot);
                    self.rig = Some((b, Rig::Hooks { since, tried, cars: all }));
                    self.drop_rig(g);
                    return None;
                }
                Rig::Hooks { since, tried, cars: all }
            }
        };
        Some((b, rig))
    }

    /// A vehicle that stands where one of the parts is about to show.
    fn in_the_way(&self, g: &mut impl Game, p: &Part, parts: &[Part]) -> bool {
        let ours = |h: Entity| parts.iter().any(|p| p.car.is_some_and(|c| c.0 == h));
        let half = if Some(p.at) == parts.last().map(|p| p.at) { TAIL_M } else { NOSE_M };
        let (a, b) = (ahead(p.at, half), ahead(p.at, -half));
        let at = [p.at[0], p.at[1], p.at[2]];
        g.streets(at, half + ROOM_M + 2.0).is_some_and(|all| all.iter().any(|n| !ours(n.handle) && far(n.pos, at) < 20.0 && aside(n.pos, a, b) < 2.2))
    }
}

#[cfg(test)]
pub(crate) mod tests;
