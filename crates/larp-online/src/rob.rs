//! What is robbed ([`seventh_house::rob`]). The robbery itself is the game's own: its glass, its
//! tills, its safes. What it gives is taken out of its bag at once and goes in the one the character
//! bought, which the server keeps. Without one, or when it is full, nothing can be broken or taken
//! there ([`crate::grasp`]); what the game would give all the same is gone, and so is the cash out of
//! a till ([`crate::wallet`]).
//!
//! The fence's tools are worked here too, with the key held down: the boot of a vehicle, and its
//! lock from a few metres off. The work ends when they walk away, are hurt or die.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use seventh_house::loot::{Kit, Load, Loot, Tool};
use seventh_house::rob::{self, flat, Did, Take, Work};
use seventh_proto::phone::{Call, Says};

use crate::cars::Cars;
use crate::condition::Change;
use crate::crowd;
use crate::deeds::Deeds;
use crate::natives::{Entity, Game};
use crate::net::{Outgoing, Shared};
use crate::theft::{self, Theft};

const LOOK_EVERY_MS: u64 = 150;
/// Who works on something is not to move more than this.
const MOVED_M: f32 = 1.2;
/// A lock is copied from this near to the vehicle; a boot is forced from behind it.
const CLONE_M: f32 = 5.0;
const BOOT_M: f32 = 4.5;
const BOOT_DOOR: u8 = 5;
const ANSWER_MS: u64 = 8_000;
const NOTE_MS: u64 = 3_500;
const ANSWERS_KEPT: usize = 8;
/// How often the game's bag is looked in, and how long it has to take something out of it.
const LOOT_EVERY_MS: u64 = 300;
const OUT_MS: u64 = 2_000;
const OUT_TRIES: u8 = 4;
/// Its bag, empty for this long, is taken off.
const EMPTY_MS: u64 = 30_000;
/// A place that is robbed is this far around at most, and so far from its counter on the street side.
const HALL_M: f32 = 40.0;
const DOOR_M: f32 = 8.0;
/// A server from before this is not asked again for so long.
const OLD_MS: u64 = 60_000;

// ---- what the key does here, between the tick, the keys and the picture ------------------------

#[derive(Debug, Default)]
pub(crate) struct Hand {
    /// What the key does here.
    pub(crate) text: Option<&'static str>,
    pub(crate) key: u8,
    /// It is down, and it is ours.
    down: bool,
    held: bool,
    /// How far the work is, 0 to 1.
    pub(crate) part: f32,
    note: Option<(String, bool, u64)>,
    /// What the bag holds and the most it may, in grams: said with what just went in it.
    bag: Option<(i64, i64)>,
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

    pub(crate) fn bag(&self, now: u64) -> Option<(i64, i64)> {
        self.bag.filter(|_| self.note(now).is_some())
    }

    pub(crate) fn say(&mut self, text: impl Into<String>, good: bool, now: u64) {
        (self.note, self.bag) = (Some((text.into(), good, now + NOTE_MS)), None);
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

/// The server's answers to what is asked here.
pub(crate) fn hear(shared: &mut Shared, says: &Says) -> bool {
    if !(rob::SAYS..=rob::SAYS + rob::ASKS).contains(&says.number) {
        return false;
    }
    shared.rob_said.push_back(says.clone());
    while shared.rob_said.len() > ANSWERS_KEPT {
        shared.rob_said.pop_front();
    }
    true
}

/// What was answered to a question, or that it took too long.
fn said(net: &Shared, number: u32, until: u64, now: u64) -> Option<Result<&str, &str>> {
    match net.rob_said.iter().rev().find(|s| s.number == number) {
        Some(s) if s.ok => Some(Ok(&s.body)),
        Some(s) => Some(Err(&s.body)),
        None if now < until => None,
        None => Some(Err("rob: Le serveur ne répond pas")),
    }
}

fn why(body: &str) -> &str {
    body.strip_prefix(rob::WHY).unwrap_or("Le serveur a refusé, réessaie")
}

// ---- the work ----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
struct Offer {
    work: Work,
    car: Entity,
    text: &'static str,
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
    /// How long it was worked on.
    done: u64,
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
    loots: Loots,
    /// Nothing can be taken where the player is: why. Whether the key was down already.
    barred: Option<&'static str>,
    pressed: bool,
}

/// What a step needs of the rest of the tick.
pub(crate) struct Around<'a> {
    pub(crate) theft: &'a mut Theft,
    pub(crate) cars: &'a Cars,
    pub(crate) deeds: &'a mut Deeds,
}

impl Rob {
    /// Once a frame in the city.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: [f32; 3], dead: bool, net: &Shared, a: &mut Around, out: &mut Vec<Outgoing>) {
        let since = now.saturating_sub(std::mem::replace(&mut self.last, now)).min(100);
        if !dead {
            self.loots.step(g, now, me, net, a.deeds, &mut self.count, out);
        }
        self.bar(g, now, ped, me, dead, &net.kit);
        if now >= self.look_at {
            self.look_at = now + LOOK_EVERY_MS;
            let free = !dead && g.vehicle_of(ped).is_none();
            self.offer = if free { self.find_car(g, me, &net.kit, a) } else { None };
            let mut h = hand();
            // The key was down before there was anything here.
            self.spent |= h.text.is_none() && self.offer.is_some() && h.down;
            h.text = self.offer.map(|o| o.text);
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
            if dead || hurt || left || !held {
                self.spent = held;
                self.stop();
            }
        }
        if let Some(offer) = self.offer.filter(|_| self.doing.is_none() && held && !self.spent) {
            let stage = Stage::Asks(ask(&mut self.count, rob::BEGIN, &offer.work, out), now + ANSWER_MS);
            self.doing = Some(Doing { offer, stage, from: me, health, done: 0 });
        }
        self.works(g, now, since, held, net, a, out);
        hand().part = self.doing.as_ref().map_or(0.0, |d| (d.done as f32 / d.offer.work.needs().work_ms() as f32).min(1.0));
    }

    /// Without a bag, or with a full one, nothing of a bank, a jeweller or a pawnbroker is broken
    /// or taken. It is said on the way in, and when the key is pressed there.
    fn bar(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: [f32; 3], dead: bool, kit: &Kit) {
        if now >= self.look_at {
            let lacks = lacks(kit).filter(|_| !dead && rob::nearest(me, HALL_M).is_some_and(|p| {
                let far = flat(p.at, me);
                // In a gun shop near by, the hands are for its counter.
                (far <= DOOR_M || g.facts(ped).inside) && !crate::gunshop::nearer(me, far)
            }));
            if let (None, Some(text)) = (self.barred, lacks) {
                hand().say(text, false, now);
            }
            self.barred = lacks;
        }
        g.hands_off(now, self.barred.is_some());
        let mut h = hand();
        let pressed = std::mem::replace(&mut self.pressed, h.down);
        if let (Some(text), true, false, None) = (self.barred, h.down, pressed, h.text) {
            h.say(text, false, now);
        }
    }

    fn stop(&mut self) {
        self.doing = None;
        // What is offered is looked at anew, for the work may have changed it.
        self.look_at = 0;
    }

    #[allow(clippy::too_many_arguments)]
    fn works(&mut self, g: &mut impl Game, now: u64, since: u64, held: bool, net: &Shared, a: &mut Around, out: &mut Vec<Outgoing>) {
        let Some(d) = &mut self.doing else { return };
        let work = d.offer.work;
        let (number, until, asks) = match d.stage {
            Stage::Works => {
                d.done += since;
                if d.done >= work.needs().work_ms() {
                    d.stage = Stage::Done(ask(&mut self.count, rob::END, &work, out), now + ANSWER_MS);
                }
                return;
            }
            Stage::Asks(number, until) => (number, until, true),
            Stage::Done(number, until) => (number, until, false),
        };
        match said(net, number, until, now) {
            None => return,
            Some(Ok(_)) if asks => {
                d.stage = Stage::Works;
                return;
            }
            Some(Ok(_)) => {
                let car = d.offer.car;
                a.theft.force(g, car);
                if matches!(work, Work::Boot { .. }) {
                    g.change(car, Change::Door { door: BOOT_DOOR, open: true });
                }
                hand().say(if matches!(work, Work::Car { .. }) { "Il est ouvert, et il le reste" } else { "C'est ouvert" }, true, now);
            }
            Some(Err(body)) => {
                tracing::info!("online: {work:?} refused: {}", why(body));
                hand().say(why(body), false, now);
            }
        }
        self.spent = held;
        self.stop();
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
            let (car, net) = (c.handle, net.unwrap_or(0));
            let offer = |work, text| Some(Offer { work, car, text });
            if theft::behind(c, me) && theft::within(c, me, BOOT_M) && kit.uses(Tool::Crowbar) > 0 {
                return offer(Work::Boot { net }, "Maintenir pour forcer le coffre");
            }
            if theft::within(c, me, CLONE_M) && kit.uses(Tool::KeyCloner) > 0 {
                return offer(Work::Car { net }, "Maintenir pour cloner la clé");
            }
        }
        None
    }

    /// Nothing of it is offered: an activity is on, or the player is inside somewhere.
    pub(crate) fn hush(&mut self) {
        (self.offer, self.doing) = (None, None);
        *hand() = Hand::default();
    }

    /// The world went, and what was in it.
    pub(crate) fn world_gone(&mut self) {
        self.hush();
        *self = Rob { count: self.count, ..Rob::default() };
    }
}

/// Why nothing can be put in their bag.
fn lacks(kit: &Kit) -> Option<&'static str> {
    match kit.bag {
        None => Some(rob::NO_BAG),
        Some(_) if Loot::ALL.iter().filter(|l| !l.is_late()).all(|l| l.info().grams > kit.room_left()) => Some(rob::FULL),
        _ => None,
    }
}

fn ask(count: &mut u32, route: &str, body: &impl serde::Serialize, out: &mut Vec<Outgoing>) -> u32 {
    *count = *count % rob::ASKS + 1;
    let number = rob::SAYS + *count;
    let body = serde_json::to_string(body).unwrap_or_default();
    out.push(Outgoing::Call(Call { number, route: route.into(), body }));
    number
}

/// "+ 4 Billets marqués, + 1 Lingot d'or"
fn taken(load: &Load) -> String {
    load.0.iter().map(|(l, n)| format!("+ {n} {}", l.info().name)).collect::<Vec<_>>().join(", ")
}

// ---- what the game gives -----------------------------------------------------------------------

/// Things on their way out of the game's bag: how many, until when, and how often it was asked.
#[derive(Clone, Copy, Debug)]
struct Goes {
    n: i64,
    until: u64,
    tries: u8,
}

/// Empties the game's own bag into the player's.
#[derive(Debug, Default)]
struct Loots {
    next: u64,
    /// Asked of the server, with what.
    asked: Option<(u32, u64, Vec<(u32, i64)>)>,
    goes: BTreeMap<u32, Goes>,
    empty_since: Option<u64>,
}

impl Loots {
    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], net: &Shared, deeds: &mut Deeds, count: &mut u32, out: &mut Vec<Outgoing>) {
        if let Some((number, until, items)) = &self.asked {
            let Some(answer) = said(net, *number, *until, now) else { return };
            match answer {
                Ok(body) => {
                    let load = serde_json::from_str::<Did>(body).unwrap_or_default().load;
                    deeds.loots(g, now, me, load.price());
                    let mut h = hand();
                    h.say(taken(&load), true, now);
                    h.bag = net.kit.bag.map(|b| (net.kit.load.grams(), b.room()));
                }
                // Not an answer of this: the loot stays where the game has it.
                Err(body) if !body.starts_with(rob::WHY) => {
                    tracing::info!("online: loot: the server does not know of it ({body})");
                    (self.asked, self.next) = (None, now + OLD_MS);
                    return;
                }
                Err(body) => hand().say(why(body), false, now),
            }
            let items = items.clone();
            self.asked = None;
            self.out(g, now, &items);
        }
        if now < self.next {
            return;
        }
        self.next = now + LOOT_EVERY_MS;
        let Some(bag) = g.belongings() else { return };
        self.goes.retain(|item, _| bag.loot.iter().any(|l| l.0 == *item));
        let mut new = Vec::new();
        for &(item, n) in &bag.loot {
            let Some(goes) = self.goes.get_mut(&item) else {
                new.push((item, n));
                continue;
            };
            if n < goes.n {
                // Gone, and some more came since.
                self.goes.remove(&item);
                new.push((item, n));
            } else if n > goes.n {
                new.push((item, n - goes.n));
            } else if now >= goes.until && goes.tries < OUT_TRIES {
                (goes.until, goes.tries) = (now + OUT_MS, goes.tries + 1);
                g.take_loot(item, goes.n);
            }
        }
        if bag.loot.is_empty() {
            let since = *self.empty_since.get_or_insert(now);
            if bag.sacks > 0 && now.saturating_sub(since) >= EMPTY_MS {
                self.empty_since = None;
                g.drop_sacks();
            }
        } else {
            self.empty_since = None;
        }
        if new.is_empty() {
            return;
        }
        tracing::info!("online: loot: the game gave {}", new.iter().map(|(i, n)| format!("{i:08x} x{n}")).collect::<Vec<_>>().join(", "));
        // Whoever took it and lost it again robbed the place all the same.
        deeds.loots(g, now, me, 0);
        if let Some(text) = lacks(&net.kit) {
            hand().say(text, false, now);
            return self.out(g, now, &new);
        }
        new.truncate(rob::MOST_KINDS);
        let number = ask(count, rob::TAKE, &Take { items: new.clone() }, out);
        self.asked = Some((number, now + ANSWER_MS, new));
    }

    fn out(&mut self, g: &mut impl Game, now: u64, items: &[(u32, i64)]) {
        for &(item, n) in items {
            let goes = self.goes.entry(item).or_insert(Goes { n: 0, until: 0, tries: 0 });
            (goes.n, goes.until) = (goes.n + n, now + OUT_MS);
            g.take_loot(item, n);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
