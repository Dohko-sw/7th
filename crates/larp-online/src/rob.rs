//! Robberies with a bag, as this game shows and plays them ([`seventh_house::rob`]). What there is
//! to take, and what was taken, is the server's: this asks it when the player begins to work on
//! something and when they are done, and shows what it says, the same for all who are there. The
//! key is held down for all of it, and the work ends when they walk away, are hurt or die.
//!
//! The fence's tools work here too: a locked door of such a place, the boot of a vehicle, and its
//! lock from a few metres off. The vault is drilled by hand: the drill heats while it turns, and
//! too hot it is stuck for a while.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard};

use seventh_house::catalogue::key;
use seventh_house::loot::{Kit, Load, Loot, Tool};
use seventh_house::rob::{self, flat, handful, place, Did, Points, Scene, Shop, What, Work, REACH_M};
use seventh_proto::phone::{Call, Says};

use crate::atlas::Kind;
use crate::cars::Cars;
use crate::condition::Change;
use crate::crowd;
use crate::deeds::Deeds;
use crate::house::scene::{Coming, gone, step};
use crate::natives::{Entity, Game, MapDoor};
use crate::net::{Outgoing, Shared};
use crate::rings::{self, By};
use crate::theft::{self, Theft};

const LOOK_EVERY_MS: u64 = 150;
const DOORS_EVERY_MS: u64 = 700;
/// Who works on something is not to move more than this.
const MOVED_M: f32 = 1.2;
const TALL_M: f32 = 2.5;
const DOOR_M: f32 = 2.2;
/// A lock is copied from this near to the vehicle; a boot is forced from behind it.
const CLONE_M: f32 = 5.0;
const BOOT_M: f32 = 4.5;
const BOOT_DOOR: u8 = 5;
const ANSWER_MS: u64 = 8_000;
const NOTE_MS: u64 = 3_500;
/// The drill turns for so long in all. It is hot after the one and cold again after the other, so
/// that who does it best is done in [`What::open_ms`] and a little.
const DRILLS_MS: f32 = 48_000.0;
const HEATS_MS: f32 = 6_000.0;
const COOLS_MS: f32 = 4_000.0;
const STUCK_MS: u64 = 5_000;
/// The drill may rest in the hole for so long.
const RESTS_MS: u64 = 12_000;
/// The middle of a body over the ground.
const BODY_M: f32 = 1.0;
const ANSWERS_KEPT: usize = 8;

// ---- what the key does here, between the tick, the keys and the picture ------------------------

#[derive(Debug, Default)]
pub(crate) struct Hand {
    /// What the key does here.
    pub(crate) text: Option<&'static str>,
    pub(crate) key: u8,
    /// It is down, and it is ours.
    down: bool,
    held: bool,
    /// How far the work is, and how hot the drill, 0 to 1.
    pub(crate) part: f32,
    pub(crate) heat: Option<f32>,
    pub(crate) stuck: bool,
    note: Option<(String, bool, u64)>,
    /// What the bag holds and has room for, in grams, at a place to rob.
    pub(crate) bag: Option<(i64, i64)>,
}

impl Hand {
    /// One look at the key; whether it is ours now.
    pub(crate) fn act(&mut self, held: bool, key: u8, may: bool) -> bool {
        let ours = may && self.text.is_some();
        (self.key, self.down, self.held) = (key, held, held && ours);
        ours
    }

    pub(crate) fn note(&self, now: u64) -> Option<(&str, bool)> {
        self.note.as_ref().filter(|n| now < n.2).map(|n| (n.0.as_str(), n.1))
    }

    fn say(&mut self, text: impl Into<String>, good: bool, now: u64) {
        self.note = Some((text.into(), good, now + NOTE_MS));
    }
}

#[cfg(not(test))]
pub(crate) fn hand() -> MutexGuard<'static, Hand> {
    static HAND: std::sync::LazyLock<Mutex<Hand>> = std::sync::LazyLock::new(Mutex::default);
    HAND.lock().unwrap_or_else(|e| e.into_inner())
}

/// Each test has its own.
#[cfg(test)]
pub(crate) fn hand() -> MutexGuard<'static, Hand> {
    thread_local!(static HAND: &'static Mutex<Hand> = Box::leak(Box::default()));
    HAND.with(|h| *h).lock().unwrap_or_else(|e| e.into_inner())
}

/// What the server says of a place, and its answers.
pub(crate) fn hear(shared: &mut Shared, says: &Says) -> bool {
    match says.number {
        rob::SCENE => shared.rob = serde_json::from_str::<Option<Scene>>(&says.body).ok().flatten().map(Arc::new),
        n if (rob::SCENE..=rob::SCENE + rob::ASKS).contains(&n) => {
            shared.rob_said.push_back(says.clone());
            while shared.rob_said.len() > ANSWERS_KEPT {
                shared.rob_said.pop_front();
            }
        }
        _ => return false,
    }
    true
}

// ---- the work ----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
struct Offer {
    work: Work,
    car: Option<Entity>,
    ms: u64,
    drill: bool,
    text: &'static str,
    /// Broken open, this rings the alarm of its place.
    rings: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Asked whether it may begin.
    Asks(u32, u64),
    Works,
    /// Told that it is done.
    Done(u32, u64),
}

#[derive(Debug)]
struct Doing {
    offer: Offer,
    stage: Stage,
    from: [f32; 3],
    health: Option<i32>,
    since: u64,
    /// The key was held last.
    held_at: u64,
    /// How long it was worked on.
    done: f32,
    heat: f32,
    stuck: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Rob {
    look_at: u64,
    last: u64,
    count: u32,
    offer: Option<Offer>,
    doing: Option<Doing>,
    /// The key has to be let go before it does anything again.
    spent: bool,
    /// The doors around a place to rob, and those this game opened.
    doors: Vec<MapDoor>,
    doors_at: u64,
    opened: BTreeSet<u64>,
    show: Show,
    measure: Option<Measure>,
    measured_at: u64,
}

/// What a step needs of the rest of the tick.
pub(crate) struct Around<'a> {
    pub(crate) theft: &'a mut Theft,
    pub(crate) cars: &'a Cars,
    pub(crate) deeds: &'a mut Deeds,
    /// The seller of the place the player is at, once seen.
    pub(crate) counter: &'a dyn Fn(Kind, [f32; 3]) -> Option<[f32; 3]>,
}

impl Rob {
    /// Once a frame in the city.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: [f32; 3], dead: bool, net: &Shared, a: &mut Around, out: &mut Vec<Outgoing>) {
        let since = now.saturating_sub(std::mem::replace(&mut self.last, now)).min(100) as f32;
        let scene = net.rob.as_deref();
        self.show.set(now, scene);
        self.show.step(g, now);
        self.measures(g, now, me, scene, a, out);
        if now >= self.doors_at {
            self.doors_at = now + DOORS_EVERY_MS;
            self.keep_doors(g, me, scene, &net.kit);
        }
        let feet = [me[0], me[1], me[2] - BODY_M];
        let mut hint = None;
        if now >= self.look_at {
            self.look_at = now + LOOK_EVERY_MS;
            let free = !dead && g.vehicle_of(ped).is_none();
            (self.offer, hint) = if free { self.find(g, me, feet, scene, &net.kit, a) } else { (None, None) };
            let mut h = hand();
            // The key was down before there was anything here.
            self.spent |= h.text.is_none() && self.offer.is_some() && h.down;
            h.text = self.offer.map(|o| o.text);
            h.bag = scene.filter(|_| net.kit.bag.is_some()).map(|_| (net.kit.load.grams(), net.kit.load.grams() + net.kit.room_left()));
        }
        let (held, down) = {
            let h = hand();
            (h.held, h.down)
        };
        self.spent &= down;
        let health = g.health_of(ped).map(|h| h.0);
        // What was told done is the server's to answer, whatever becomes of who did it.
        if let Some(d) = self.doing.as_ref().filter(|d| !matches!(d.stage, Stage::Done(..))) {
            let hurt = matches!((d.health, health), (Some(was), Some(is)) if is < was);
            let left = flat(d.from, me) > MOVED_M || (d.from[2] - me[2]).abs() > MOVED_M;
            let rests = if d.offer.drill { RESTS_MS } else { 0 };
            let lets_go = !held && now.saturating_sub(d.held_at) > rests;
            if dead || hurt || left || lets_go {
                self.spent = held;
                self.stop();
            }
        }
        if let Some(offer) = self.offer.filter(|_| self.doing.is_none() && held && !self.spent) {
            let stage = Stage::Asks(self.ask(rob::BEGIN, &offer.work, out), now + ANSWER_MS);
            self.doing = Some(Doing { offer, stage, from: me, health, since: now, held_at: now, done: 0.0, heat: 0.0, stuck: 0 });
        }
        self.works(g, now, since, held, me, net, a, out);
        let mut h = hand();
        if let Some(text) = hint {
            h.say(text, false, now);
        }
        let d = self.doing.as_ref();
        h.part = d.map_or(0.0, |d| (d.done / d.offer.held_ms()).min(1.0));
        h.heat = d.filter(|d| d.offer.drill).map(|d| d.heat);
        h.stuck = d.is_some_and(|d| now < d.stuck);
    }

    fn ask(&mut self, route: &str, body: &impl serde::Serialize, out: &mut Vec<Outgoing>) -> u32 {
        self.count = self.count % rob::ASKS + 1;
        let number = rob::SCENE + self.count;
        let body = serde_json::to_string(body).unwrap_or_default();
        out.push(Outgoing::Call(Call { number, route: route.into(), body }));
        number
    }

    fn stop(&mut self) {
        self.doing = None;
        // What is offered is looked at anew, for the work may have changed it.
        self.look_at = 0;
    }

    #[allow(clippy::too_many_arguments)]
    fn works(&mut self, g: &mut impl Game, now: u64, since: f32, held: bool, me: [f32; 3], net: &Shared, a: &mut Around, out: &mut Vec<Outgoing>) {
        let Some(d) = &mut self.doing else { return };
        if held {
            d.held_at = now;
        }
        if d.offer.drill {
            if now < d.stuck {
                d.heat = (d.heat - since / STUCK_MS as f32).max(0.0);
            } else if held {
                d.done += since;
                d.heat += since / HEATS_MS;
                if d.heat >= 1.0 {
                    (d.heat, d.stuck) = (1.0, now + STUCK_MS);
                }
            } else {
                d.heat = (d.heat - since / COOLS_MS).max(0.0);
            }
            // It is not to be let go of because it is stuck.
            if now < d.stuck {
                d.held_at = now;
            }
        } else if held {
            d.done += since;
        }
        let (Stage::Asks(number, until) | Stage::Done(number, until)) = d.stage else {
            if d.done >= d.offer.held_ms() && now.saturating_sub(d.since) >= d.offer.ms {
                let work = d.offer.work;
                let number = self.ask(rob::END, &work, out);
                self.doing.iter_mut().for_each(|d| d.stage = Stage::Done(number, now + ANSWER_MS));
            }
            return;
        };
        let (offer, asks) = (d.offer, matches!(d.stage, Stage::Asks(..)));
        let said = match net.rob_said.iter().rev().find(|s| s.number == number) {
            Some(s) if s.ok => Ok(s.body.as_str()),
            Some(s) => Err(s.body.strip_prefix(rob::WHY).unwrap_or("Le serveur a refusé, réessaie")),
            None if now < until => return,
            None => Err("Le serveur ne répond pas"),
        };
        match said {
            Ok(_) if asks => {
                d.stage = Stage::Works;
                if offer.rings.is_some() {
                    a.deeds.loots(g, now, me, 0, offer.rings);
                }
            }
            Ok(body) => {
                let did: Did = serde_json::from_str(body).unwrap_or_default();
                if let Some(car) = offer.car {
                    a.theft.force(g, car);
                    if matches!(offer.work, Work::Boot { .. }) {
                        g.change(car, Change::Door { door: BOOT_DOOR, open: true });
                    }
                }
                // From one handful to the next the key stays down; what is forced is forced once.
                self.spent = held && !matches!(offer.work, Work::Spot { .. });
                if did.opened && offer.rings.is_none() {
                    hand().say(if matches!(offer.work, Work::Car { .. }) { "Il est ouvert, et il le reste" } else { "C'est ouvert" }, true, now);
                }
                if !did.load.is_empty() {
                    a.deeds.loots(g, now, me, did.load.price(), None);
                    hand().say(taken(&did.load), true, now);
                }
                self.stop();
            }
            Err(why) => {
                tracing::info!("online: a robbery: {:?} refused: {why}", offer.work);
                hand().say(why, false, now);
                self.spent = held;
                self.stop();
            }
        }
    }

    /// What the key would do here, or why it does nothing.
    fn find(&self, g: &mut impl Game, me: [f32; 3], feet: [f32; 3], scene: Option<&Scene>, kit: &Kit, a: &Around) -> (Option<Offer>, Option<&'static str>) {
        let of = scene.filter(|s| !s.closed).and_then(|s| Some((s, place(s.place)?)));
        if let Some((s, p)) = of {
            let near = |at: &[f32; 4]| flat(xyz(*at), feet) <= REACH_M && (at[2] - feet[2]).abs() <= TALL_M;
            let has = |i: &usize| !matches!(s.left.get(*i), Some(Some(left)) if left.is_empty());
            let by = |i: &usize| flat(xyz(s.spots[*i].at), feet);
            let here = (0..s.spots.len()).filter(|i| near(&s.spots[*i].at)).filter(has).min_by(|a, b| by(a).total_cmp(&by(b)));
            if let Some(i) = here {
                let (what, work) = (s.spots[i].what, Work::Spot { place: s.place, spot: i as u8 });
                let offer = |ms, drill, text, rings| Some(Offer { work, car: None, ms, drill, text, rings });
                return match s.left.get(i) {
                    Some(Some(left)) if kit.bag.is_some() && handful(left, kit.room_left()).is_empty() => (None, Some("Ton sac est plein : vide-le dans un coffre de véhicule")),
                    Some(Some(_)) => (offer(rob::HANDFUL_MS, false, "Maintenir pour prendre le butin", None), None),
                    _ => (offer(what.open_ms(), what == What::Vault, held_for(what), Some(stars(p.shop, what))), None),
                };
            }
            if kit.uses(Tool::SnapGun) > 0 && p.shop != Shop::Pawn {
                let near = |d: &&MapDoor| flat(d.at, feet) <= DOOR_M && (d.at[2] - feet[2]).abs() <= TALL_M && d.is_locked() && !s.doors.contains(&d.id);
                if let Some(d) = self.doors.iter().filter(near).min_by(|a, b| flat(a.at, feet).total_cmp(&flat(b.at, feet))) {
                    let work = Work::Door { place: s.place, id: d.id, at: d.at };
                    return (Some(Offer { work, car: None, ms: Tool::SnapGun.work_ms(), drill: false, text: "Maintenir pour crocheter la porte", rings: None }), None);
                }
            }
        }
        (self.find_car(g, me, kit, a), None)
    }

    fn find_car(&self, g: &mut impl Game, me: [f32; 3], kit: &Kit, a: &Around) -> Option<Offer> {
        if kit.uses(Tool::Crowbar) + kit.uses(Tool::KeyCloner) == 0 {
            return None;
        }
        let near = g.streets(me, CLONE_M + 1.0)?;
        let driven = |car: Entity| near.iter().any(|n| n.ride.is_some_and(|r| r.vehicle == car));
        let far = |n: &&crowd::Near| flat(n.pos, me);
        let mut cars: Vec<&crowd::Near> = near.iter().filter(|n| n.kind == crowd::Kind::Vehicle && !n.train && !n.dead && !driven(n.handle)).collect();
        cars.sort_by(|a, b| far(a).total_cmp(&far(b)));
        for c in cars {
            let net = a.cars.net_of(c.handle);
            // Made by a script and nobody's: something of ours, a shop's or a home's.
            if c.mission && net.is_none() || !a.theft.is_locked(g, c.handle) {
                continue;
            }
            let (car, net) = (Some(c.handle), net.unwrap_or(0));
            let offer = |work, tool: Tool, text| Some(Offer { work, car, ms: tool.work_ms(), drill: false, text, rings: None });
            if theft::behind(c, me) && theft::within(c, me, BOOT_M) && kit.uses(Tool::Crowbar) > 0 {
                return offer(Work::Boot { net }, Tool::Crowbar, "Maintenir pour forcer le coffre");
            }
            if theft::within(c, me, CLONE_M) && kit.uses(Tool::KeyCloner) > 0 {
                return offer(Work::Car { net }, Tool::KeyCloner, "Maintenir pour cloner la clé");
            }
        }
        None
    }

    /// The doors picked at a place stay open for everyone who is there, until it is whole again.
    fn keep_doors(&mut self, g: &mut impl Game, me: [f32; 3], scene: Option<&Scene>, kit: &Kit) {
        let open = scene.map_or(&[][..], |s| &s.doors);
        for id in self.opened.iter().filter(|id| !open.contains(id)) {
            g.set_map_door(*id, None);
        }
        self.opened.retain(|id| open.contains(id));
        self.doors.clear();
        if scene.is_none() || open.is_empty() && kit.uses(Tool::SnapGun) == 0 {
            return;
        }
        self.doors = g.map_doors(me, rob::AROUND_M).unwrap_or_default();
        for d in self.doors.iter().filter(|d| open.contains(&d.id) && !d.is_as(false)) {
            g.set_map_door(d.id, Some(false));
            self.opened.insert(d.id);
        }
    }

    /// How many of its things stand in this game.
    #[cfg(test)]
    pub(crate) fn seen(&self, g: &crate::remotes::fake::FakeGame) -> usize {
        self.show.things.iter().filter(|t| matches!(t.coming, Coming::Standing(e) if g.existing.contains(&e))).count()
    }

    /// Nothing of it is offered: an activity is on, or the player is inside somewhere.
    pub(crate) fn hush(&mut self) {
        (self.offer, self.doing, self.measure) = (None, None, None);
        rings::set(By::Rob, &[]);
        self.show.rings.clear();
        *hand() = Hand::default();
    }

    /// The world went, and what was in it.
    pub(crate) fn world_gone(&mut self) {
        self.hush();
        *self = Rob { count: self.count, ..Rob::default() };
    }
}

impl Offer {
    /// How long the key is held for it in all.
    fn held_ms(&self) -> f32 {
        if self.drill { DRILLS_MS } else { self.ms as f32 }
    }
}

fn held_for(what: What) -> &'static str {
    match what {
        What::Case => "Maintenir pour briser la vitrine",
        What::Till => "Maintenir pour forcer la caisse",
        What::Safe => "Maintenir pour forcer le coffre",
        What::Vault => "Maintenir pour percer, relâcher quand ça chauffe",
    }
}

fn stars(shop: Shop, what: What) -> u8 {
    match (shop, what) {
        (_, What::Vault) => 3,
        (Shop::Pawn, _) => 1,
        _ => 2,
    }
}

/// "+ 4 Billets marqués, + 1 Lingot d'or"
fn taken(load: &Load) -> String {
    load.0.iter().map(|(l, n)| format!("+ {n} {}", l.info().name)).collect::<Vec<_>>().join(", ")
}

fn xyz([x, y, z, _]: [f32; 4]) -> [f32; 3] {
    [x, y, z]
}

// ---- what is seen of it ------------------------------------------------------------------------

const CASE: &str = "prop_am_display_jeweller_01k";
const TILL: &str = "prop_am_till_01a";
const DRAWERS: &str = "prop_am_cabinet_drawers_04a";
const SAFE: &str = "prop_am_rob_safe_reinforced_medium_01a";
const VAULT: &str = "prop_am_rob_safe_reinforced_large_01a";
/// From where one works to the middle of the thing, and to what was in it.
const AHEAD_M: f32 = 0.85;
const HEAP_M: f32 = 0.35;
/// A model whose size the game does not say is taken for this.
const SIZE_M: ([f32; 3], [f32; 3]) = ([-0.1, -0.06, 0.0], [0.1, 0.06, 0.08]);
const TABLE_M: f32 = 0.9;
/// The sizes are waited for this long.
const SIZES_MS: u64 = 4_000;
/// How a heap lies: so many across and deep, then one more layer; and what one spot shows at most.
const ACROSS: usize = 5;
const DEEP: usize = 3;
const MOST: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Put {
    model: u64,
    at: [f32; 3],
    /// Degrees.
    turn: f32,
}

#[derive(Debug)]
struct Thing {
    put: Put,
    coming: Coming,
    seen: bool,
}

/// The cases, the tills and the safes, and what lies there of what was in them.
#[derive(Debug, Default)]
struct Show {
    scene: Option<Scene>,
    since: u64,
    made: bool,
    things: Vec<Thing>,
    doomed: Vec<(Option<u32>, Option<Entity>)>,
    rings: Vec<rings::Spot>,
}

fn models(what: What) -> &'static [&'static str] {
    match what {
        What::Case => &[CASE],
        What::Till => &[DRAWERS, TILL],
        What::Safe => &[SAFE],
        What::Vault => &[VAULT],
    }
}

/// How many of a kind one object stands for, so that a vault is a heap and not a hill.
fn per(what: What, loot: Loot) -> u32 {
    match (what, loot) {
        (What::Vault, Loot::Bills) => 7,
        (What::Vault, Loot::Gold) => 1,
        (What::Vault, _) => 3,
        _ => 1,
    }
}

fn puts(s: &Scene, size: &dyn Fn(u64) -> ([f32; 3], [f32; 3])) -> Vec<Put> {
    let mut all = Vec::new();
    for (i, spot) in s.spots.iter().enumerate() {
        let [x, y, z, h] = spot.at;
        let (sin, cos) = h.sin_cos();
        let (ahead, aside) = ([-sin, cos], [cos, sin]);
        // It faces who works on it.
        let turn = h.to_degrees() + 180.0;
        let mut top = z;
        for name in models(spot.what) {
            let model = key(name);
            let (low, high) = size(model);
            all.push(Put { model, at: [x + ahead[0] * AHEAD_M, y + ahead[1] * AHEAD_M, top - low[2]], turn });
            top += high[2] - low[2];
        }
        let Some(Some(left)) = s.left.get(i).filter(|_| !s.closed) else { continue };
        // Of a case it lies on top; of the others at their foot.
        let (far, up) = if spot.what == What::Case { (AHEAD_M, top) } else { (HEAP_M, z) };
        let (mut row, mut n) = (0.0, 0);
        for (&loot, &has) in &left.0 {
            let model = key(loot.info().model);
            let (low, high) = size(model);
            let is: [f32; 3] = std::array::from_fn(|k| (high[k] - low[k]).clamp(0.03, 0.6) * 1.06);
            let many = (has.div_ceil(per(spot.what, loot)) as usize).min(MOST - n);
            for k in 0..many {
                let (a, rest) = (k % ACROSS, k / ACROSS);
                let (b, c) = (rest % DEEP, rest / DEEP);
                let across = (a as f32 - (many.min(ACROSS) - 1) as f32 * 0.5) * is[0];
                let deep = far + row - b as f32 * is[1];
                let at = [x + ahead[0] * deep + aside[0] * across, y + ahead[1] * deep + aside[1] * across, up + c as f32 * is[2] / 1.06 - low[2]];
                all.push(Put { model, at, turn: turn + ((k * 7) % 11) as f32 - 5.0 });
            }
            n += many;
            row -= is[1] * many.div_ceil(ACROSS).min(DEEP) as f32 + 0.04;
        }
    }
    all
}

impl Show {
    fn set(&mut self, now: u64, scene: Option<&Scene>) {
        // Where it is measured first nothing stands yet, and the picked doors are no matter here.
        let scene = scene.filter(|s| !s.measure);
        if self.scene.as_ref() == scene {
            return;
        }
        (self.scene, self.since, self.made) = (scene.cloned(), now, false);
        let has = |s: &Scene, i: usize| !s.closed && !matches!(s.left.get(i), Some(Some(left)) if left.is_empty());
        self.rings = scene.iter().flat_map(|s| s.spots.iter().enumerate().filter(|(i, _)| has(s, *i)).map(|(_, spot)| (xyz(spot.at), REACH_M))).collect();
        rings::set(By::Rob, &self.rings);
    }

    fn step(&mut self, g: &mut dyn Game, now: u64) {
        self.doomed.retain_mut(|(ticket, entity)| gone(g, ticket, entity) == Some(false));
        if !self.made {
            let want = match &self.scene {
                None => Vec::new(),
                Some(s) => {
                    let loots = s.left.iter().flatten().flat_map(|l| l.0.keys()).map(|l| l.info().model);
                    let names: BTreeSet<&str> = s.spots.iter().flat_map(|s| models(s.what)).copied().chain(loots).collect();
                    let late = now.saturating_sub(self.since) >= SIZES_MS;
                    let loaded = names.iter().fold(true, |all, n| g.load_model(key(n)) & all);
                    if !loaded && !late {
                        return;
                    }
                    let sizes: std::collections::BTreeMap<u64, _> = names.iter().map(|n| (key(n), g.model_size(key(n)).unwrap_or(size_of(n)))).collect();
                    puts(s, &|m| sizes.get(&m).copied().unwrap_or(SIZE_M))
                }
            };
            self.made = true;
            let (stay, go): (Vec<Thing>, Vec<Thing>) = std::mem::take(&mut self.things).into_iter().partition(|t| want.contains(&t.put));
            self.things = stay;
            for put in want {
                if !self.things.iter().any(|t| t.put == put) {
                    self.things.push(Thing { put, coming: Coming::Loading(now), seen: false });
                }
            }
            self.doomed.extend(go.into_iter().filter_map(|t| match t.coming {
                Coming::Making(ticket) => Some((Some(ticket), None)),
                Coming::Standing(e) => Some((None, Some(e))),
                _ => None,
            }));
        }
        for t in &mut self.things {
            step(&mut t.coming, t.put.model, t.put.at, t.put.turn, false, now, g);
            if let (Coming::Standing(e), false) = (t.coming, t.seen) {
                g.show_from_afar(e);
                t.seen = true;
            }
        }
    }
}

fn size_of(name: &str) -> ([f32; 3], [f32; 3]) {
    if [CASE, DRAWERS].contains(&name) { ([-0.4, -0.3, 0.0], [0.4, 0.3, TABLE_M]) } else { SIZE_M }
}

// ---- where the spots of a place are ------------------------------------------------------------

/// From the middle of a place: as far as this is looked at, by steps, and in so many directions.
const FAR_M: [f32; 5] = [2.0, 3.5, 5.0, 6.5, 8.0];
const WAYS: usize = 16;
const AT_ONCE: usize = 4;
/// The floor is the same as the middle's, and two spots are not nearer than this.
const FLOOR_M: f32 = 0.5;
const APART_M: f32 = 1.9;
/// The player is this near to the middle, for the place to be loaded, and since this long, for its
/// seller to be seen.
const IN_M: f32 = 14.0;
const LOADED_MS: u64 = 5_000;
const MEASURE_AGAIN_MS: u64 = 30_000;

/// Looks for room around the middle of a place, for a game to tell the server where its spots are.
#[derive(Debug)]
struct Measure {
    place: u16,
    since: u64,
    middle: Option<[f32; 3]>,
    next: usize,
    /// On the floor and in sight of the middle; with something behind it, like a wall.
    found: Vec<([f32; 4], bool)>,
}

impl Rob {
    fn measures(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], scene: Option<&Scene>, a: &Around, out: &mut Vec<Outgoing>) {
        let here = scene.filter(|s| s.measure && now >= self.measured_at).and_then(|s| place(s.place)).filter(|p| flat(p.at, me) <= IN_M && (p.at[2] - me[2]).abs() <= TALL_M + BODY_M);
        let Some(p) = here else {
            self.measure = None;
            return;
        };
        let m = match &mut self.measure {
            Some(m) if m.place == p.id => m,
            m => m.insert(Measure { place: p.id, since: now, middle: None, next: 0, found: Vec::new() }),
        };
        if now.saturating_sub(m.since) < LOADED_MS {
            return;
        }
        let kind = match p.shop {
            Shop::Bank => Kind::Bank,
            Shop::Jeweller => Kind::Jeweller,
            Shop::Pawn => Kind::Pawn,
        };
        let middle = *m.middle.get_or_insert_with(|| {
            let at = (a.counter)(kind, p.at).filter(|at| flat(*at, p.at) <= rob::AROUND_M * 0.6).unwrap_or(p.at);
            [at[0], at[1], g.ground([at[0], at[1], at[2] + 1.0]).filter(|z| (z - at[2]).abs() <= 1.5).unwrap_or(at[2])]
        });
        for _ in 0..AT_ONCE {
            let (far, way) = (m.next / WAYS, m.next % WAYS);
            let Some(far) = FAR_M.get(far) else { break };
            m.next += 1;
            let turn = way as f32 * std::f32::consts::TAU / WAYS as f32;
            let (sin, cos) = turn.sin_cos();
            let at = |far: f32| [middle[0] - sin * far, middle[1] + cos * far];
            let [x, y] = at(*far);
            let Some(z) = g.ground([x, y, middle[2] + 1.0]).filter(|z| (z - middle[2]).abs() <= FLOOR_M) else { continue };
            let eye = [middle[0], middle[1], middle[2] + 1.1];
            if g.sees(eye, [x, y, z + 1.1]) == Some(false) {
                continue;
            }
            let [bx, by] = at(far + AHEAD_M + 0.6);
            let wall = g.sees([x, y, z + 1.1], [bx, by, z + 1.1]) == Some(false);
            m.found.push(([x, y, z, turn], wall));
        }
        if m.next < FAR_M.len() * WAYS {
            return;
        }
        let found = std::mem::take(&mut m.found);
        (self.measure, self.measured_at) = (None, now + MEASURE_AGAIN_MS);
        match choose(found, p.spots()) {
            Some(at) => {
                tracing::info!("online: a place to rob was measured: {} around {middle:?}: {at:?}", p.id);
                self.ask(rob::POINTS, &Points { place: p.id, at }, out);
            }
            None => tracing::info!("online: no room found for the spots of place {} around {middle:?}", p.id),
        }
    }
}

/// Those against a wall first, then the nearest; the vault the farthest.
fn choose(mut found: Vec<([f32; 4], bool)>, spots: &[What]) -> Option<Vec<[f32; 4]>> {
    found.sort_by_key(|f| !f.1);
    let mut all: Vec<[f32; 4]> = Vec::new();
    let clear = |all: &[[f32; 4]], at: [f32; 4]| all.iter().all(|o| flat(xyz(*o), xyz(at)) >= APART_M);
    if spots.contains(&What::Vault) {
        let last = found.iter().rposition(|f| f.1).or(found.len().checked_sub(1))?;
        all.push(found[last].0);
    }
    for (at, _) in found {
        if all.len() < spots.len() && clear(&all, at) {
            all.push(at);
        }
    }
    // The vault is the last of a bank's.
    if spots.last() == Some(&What::Vault) {
        all.rotate_left(1);
    }
    (all.len() == spots.len()).then_some(all)
}

#[cfg(test)]
pub(crate) mod tests;
