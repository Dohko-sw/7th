//! The guards of the groups' bases, those this game makes: [`seventh_house::guards`] says where
//! they stand and what they are, the server whose game makes which.
//!
//! They stand at their post. On the grounds someone who is not of the group is told to go, then
//! they fight them; at once if they draw a weapon there or hurt one of them. A person of this game
//! only ever fights this game's own player, who is the one they are there for: the others are
//! shown them as the street's people are ([`crate::street`]), with what they hold and their shots.

use std::collections::{BTreeMap, BTreeSet};

use seventh_house::guards::{Post, kit, posts};
use seventh_house::talk::{self, Home, Watch};
use seventh_proto::fight::Hit;
use seventh_proto::{EVENT_SHOOT, NODE_WEAPON};

use super::calls::{Calls, For};
use super::*;
use crate::engine::PedTask;
use crate::natives::As as Dress;
use crate::remotes::RemotePeds;
use crate::street::Street;
use crate::walk::Go;

/// The ground is loaded this near, and they are made there.
const MAKE_M: f32 = 140.0;
/// Without grounds of its own, this much around the door is the base's.
const DOORSTEP_M: f32 = 9.0;
/// Above or below the ground of the base: somewhere else.
const HIGH_M: f32 = 14.0;
/// On the grounds for this long: told to go, then shot at.
const WARN_MS: u64 = 2_500;
const LEAVE_MS: u64 = 15_000;
/// With a gun in hand there, that soon; aiming it, sooner.
const ARMED_MS: u64 = 5_000;
const AIMS_MS: u64 = 800;
/// They go no farther from their post, nor after someone farther from it.
const REACH_M: f32 = 60.0;
const SIGHT_M: f32 = 80.0;
const ANGRY_MS: u64 = 60_000;
const ALARM_EVERY_MS: u64 = 10_000;
const ORDER_EVERY_MS: u64 = 2_500;
const WALK_EVERY_MS: u64 = 4_000;
/// Not back by then: put there.
const WALK_MOST_MS: u64 = 30_000;
const AT_POST_M: f32 = 1.2;
const OFF_POST_M: f32 = 2.5;
const RETRY_MS: u64 = 5_000;
const MODEL_WAIT_MS: u64 = 15_000;
const SHOT_EVERY_MS: u64 = 120;
const HAND_EVERY_MS: u64 = 1_000;
/// A dead one lies there for so long.
const LIES_MS: u64 = 45_000;
const ROUNDS: u32 = 900;
/// The middle of a body above the ground.
const HALF_M: f32 = 1.0;

/// A guard this game makes.
#[derive(Debug)]
struct Body {
    post: Post,
    model: u64,
    weapon: u32,
    accuracy: i32,
    foe: bool,
    ped: Option<Entity>,
    task: Option<u32>,
    /// The model was asked for.
    asked: Option<u64>,
    next: u64,
    /// As the server numbers it, once told; and what was told of its hand.
    net: u16,
    hand: Option<bool>,
    hand_at: u64,
    health: Option<i32>,
    fights: Option<u64>,
    shot_at: u64,
    /// On the way back to its post, since.
    back: Option<(u64, u64)>,
    dead: Option<u64>,
}

/// Where the player should not be, and since when.
#[derive(Debug, Clone, Copy)]
struct Trespass {
    home: i64,
    since: u64,
    told: bool,
    armed: Option<u64>,
    aims: Option<u64>,
}

#[derive(Debug, Default)]
pub(super) struct Guards {
    watches: Vec<Watch>,
    bodies: BTreeMap<(i64, u8), Body>,
    trespass: Option<Trespass>,
    /// The base whose guards are after the player, and until when.
    angry: Option<(i64, u64)>,
    alarm_at: u64,
    made: u32,
}

/// What the guards need of the rest of the game.
pub(crate) struct Around<'a> {
    pub street: &'a mut Street,
    pub passers: &'a mut RemotePeds,
    /// What the others' games did to those of this one.
    pub hits: Vec<Hit>,
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn on_grounds(h: &Home, at: [f32; 3]) -> bool {
    let zone = h.site.as_ref().filter(|s| s.zone.len() >= 3);
    (at[2] - h.door[2]).abs() <= HIGH_M && zone.map_or_else(|| flat(at, xyz(h.door)) <= DOORSTEP_M, |s| s.holds(at))
}

impl Guards {
    pub fn set(&mut self, watches: Vec<Watch>) {
        self.watches = watches;
    }

    /// The others' that the player may fight.
    pub fn foes(&self) -> BTreeSet<u16> {
        let men = self.watches.iter().filter(|w| w.foe).flat_map(|w| &w.men);
        men.filter(|m| !m.mine && !m.dead && m.net != 0).map(|m| m.net).collect()
    }

    /// None of them is here any more: the player went in somewhere, or left.
    pub fn clear(&mut self, g: &mut impl Game, around: &mut Around) {
        for (_, b) in std::mem::take(&mut self.bodies) {
            b.gone(g, around);
        }
        around.street.posts.clear();
        (self.trespass, self.angry) = (None, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &mut impl Game, now: u64, me: (Entity, [f32; 3], bool), homes: &[Home], calls: &mut Calls, around: &mut Around, out: &mut Vec<Outgoing>) {
        if self.watches.is_empty() && self.bodies.is_empty() {
            return;
        }
        self.muster(g, now, homes, around);
        self.watch_player(g, now, me, homes, calls);
        let mut starts = self.bodies.values().all(|b| b.task.is_none());
        let mut hurt = None;
        for (&(home, slot), b) in &mut self.bodies {
            let name = |net| talk::Post { home, slot, net };
            let Some(ped) = b.ped else {
                if (starts || b.task.is_some()) && flat(me.1, b.post.at) <= MAKE_M {
                    b.make(g, now);
                    starts = false;
                    if b.ped.is_some() {
                        self.made += 1;
                        tracing::info!("online: guards: number {slot} of base {home} stands ({} made so far)", self.made);
                    }
                }
                continue;
            };
            if let Some(at) = b.dead {
                if now.saturating_sub(at) >= LIES_MS {
                    b.net = 0;
                    around.street.posts.remove(&ped);
                    g.delete_ped(ped);
                    b.ped = None;
                }
                continue;
            }
            if !g.entity_exists(ped) {
                around.street.posts.remove(&ped);
                (b.ped, b.net, b.next) = (None, 0, now + RETRY_MS);
                continue;
            }
            around.street.posts.insert(ped);
            for hit in around.hits.iter().filter(|h| b.net != 0 && h.victim == b.net && b.foe) {
                let has = g.health_of(ped).map_or(0, |h| h.0);
                g.set_health(ped, has - hit.damage as i32, None);
                b.health = Some(has - hit.damage as i32);
            }
            if g.is_dead(ped) {
                b.dead = Some(now);
                calls.ask(talk::GUARD_DOWN, &name(b.net), For::Page { n: 0 }, now);
                hurt = Some(home);
                continue;
            }
            // What the server calls it: another each time it is shared again.
            if let Some(net) = around.street.net_of(ped).filter(|&n| n != b.net) {
                (b.net, b.hand) = (net, None);
                calls.ask(talk::GUARD_IS, &name(net), For::Page { n: 0 }, now);
            }
            if b.foe {
                let has = g.health_of(ped).map(|h| h.0);
                if let (Some(was), Some(is)) = (b.health, has)
                    && is < was
                    && g.hurt_by(ped, me.0)
                {
                    g.forget_hurt(ped);
                    hurt = Some(home);
                }
                b.health = has;
            }
            let angry = self.watches.iter().any(|w| w.home == home && w.foe && w.alarm) || self.angry.is_some_and(|a| a.0 == home && now < a.1);
            let after = b.foe && angry && !me.2 && flat(me.1, b.post.at) <= SIGHT_M && g.coords(ped).is_some_and(|p| flat(p, b.post.at) <= REACH_M);
            b.carry_on(g, now, ped, me, after, out);
        }
        if let Some(home) = hurt {
            self.provoked(now, home, calls);
        }
    }

    /// Those this game is to make, and no others.
    fn muster(&mut self, g: &mut impl Game, now: u64, homes: &[Home], around: &mut Around) {
        let mut wanted: BTreeMap<(i64, u8), (Post, u8, bool)> = BTreeMap::new();
        for w in &self.watches {
            let Some(h) = homes.iter().find(|h| h.id == w.home) else { continue };
            let all = posts(h.door, h.site.as_ref(), w.tier, w.more.into());
            let arms = if w.armed == 0 { w.tier } else { w.armed };
            for (slot, (m, p)) in w.men.iter().zip(all).enumerate() {
                let key = (w.home, slot as u8);
                // Who died here lies here for a while.
                let lies = self.bodies.get(&key).is_some_and(|b| b.dead.is_some() && b.ped.is_some());
                if m.mine && !m.dead || lies {
                    wanted.insert(key, (p, arms, w.foe));
                }
            }
        }
        let bodies = std::mem::take(&mut self.bodies);
        for (key, b) in bodies {
            match wanted.get(&key) {
                Some(w) if w.0 == b.post && w.2 == b.foe && (b.dead.is_none() || b.ped.is_some()) => drop(self.bodies.insert(key, b)),
                _ => b.gone(g, around),
            }
        }
        for (key, (post, tier, foe)) in wanted {
            self.bodies.entry(key).or_insert_with(|| {
                let k = kit(tier);
                let model = k.models[(key.0 as usize).wrapping_add(key.1 as usize) % k.models.len()];
                Body {
                    post,
                    model,
                    weapon: k.weapon,
                    accuracy: k.accuracy,
                    foe,
                    ped: None,
                    task: None,
                    asked: None,
                    next: now,
                    net: 0,
                    hand: None,
                    hand_at: 0,
                    health: None,
                    fights: None,
                    shot_at: 0,
                    back: None,
                    dead: None,
                }
            });
        }
    }

    /// Whether the player is where they should not be, and what comes of it.
    fn watch_player(&mut self, g: &mut impl Game, now: u64, me: (Entity, [f32; 3], bool), homes: &[Home], calls: &mut Calls) {
        let alive = |w: &&Watch| w.foe && w.men.iter().any(|m| !m.dead);
        let on = self.watches.iter().filter(alive).find_map(|w| homes.iter().find(|h| h.id == w.home && on_grounds(h, me.1)));
        let Some(h) = on.filter(|_| !me.2) else {
            self.trespass = None;
            return;
        };
        let new = Trespass { home: h.id, since: now, told: false, armed: None, aims: None };
        let mut t = self.trespass.filter(|t| t.home == h.id).unwrap_or(new);
        let armed = g.held_weapon(me.0).is_some_and(|w| g.is_gun(w));
        t.armed = armed.then(|| t.armed.unwrap_or(now));
        t.aims = (armed && g.aims()).then(|| t.aims.unwrap_or(now));
        let calm = self.angry.is_none_or(|a| a.0 != h.id || now >= a.1);
        if calm && !t.told && now.saturating_sub(t.since) >= WARN_MS {
            t.told = true;
            let whose = h.group.as_deref().unwrap_or("un groupe");
            tell(&format!("Terrain gardé par {whose} : pars tout de suite, ou les gardes tirent."));
        }
        let long = |since: Option<u64>, ms: u64| since.is_some_and(|s| now.saturating_sub(s) >= ms);
        let enough = long(Some(t.since), LEAVE_MS) || long(t.armed, ARMED_MS) || long(t.aims, AIMS_MS) || armed && g.shooting(me.0);
        self.trespass = Some(t);
        if enough {
            self.provoked(now, h.id, calls);
        }
    }

    fn provoked(&mut self, now: u64, home: i64, calls: &mut Calls) {
        if self.angry.is_none_or(|a| a.0 != home || now >= a.1) {
            tracing::info!("online: guards: those of base {home} fight the player");
            self.alarm_at = 0;
        }
        self.angry = Some((home, now + ANGRY_MS));
        if now >= self.alarm_at {
            self.alarm_at = now + ALARM_EVERY_MS;
            calls.ask(talk::ALARM, &Id { id: home }, For::Page { n: 0 }, now);
        }
    }
}

#[cfg(test)]
impl Guards {
    /// The server calls this one so.
    pub fn named(&mut self, slot: u8, net: u16) {
        self.bodies.iter_mut().filter(|b| b.0.1 == slot).for_each(|b| b.1.net = net);
    }
}

impl Body {
    fn gone(self, g: &mut impl Game, around: &mut Around) {
        if let Some(t) = self.task {
            around.passers.abandon(t);
        }
        if let Some(p) = self.ped {
            around.street.posts.remove(&p);
            g.delete_ped(p);
        }
    }

    fn make(&mut self, g: &mut impl Game, now: u64) {
        if let Some(t) = self.task {
            match g.poll_ped(t) {
                PedTask::Waiting => {}
                PedTask::Refused => (self.task, self.next) = (None, now + RETRY_MS),
                PedTask::Done(e) => {
                    (self.task, self.asked, self.ped) = (None, None, Some(e));
                    g.show_body(e);
                    if self.foe {
                        g.make_guard(e, self.accuracy);
                    } else {
                        g.make_passive(e);
                    }
                    g.give_weapon(e, self.weapon, ROUNDS);
                }
            }
            return;
        }
        if now < self.next || self.dead.is_some() {
            return;
        }
        let since = *self.asked.get_or_insert(now);
        let late = now.saturating_sub(since) >= MODEL_WAIT_MS;
        let [x, y, z] = self.post.at;
        let floor = g.ground([x, y, z + 2.0]).filter(|f| (f - z).abs() <= 4.0);
        if !g.request_model(self.model) {
            if late {
                (self.asked, self.next) = (None, now + 4 * RETRY_MS);
                tracing::info!("online: guards: the model {:#018x} does not come", self.model);
            }
            return;
        }
        // The ground may not be there yet.
        let Some(z) = floor.or(late.then_some(z)) else { return };
        self.post.at[2] = z;
        self.task = g.start_ped(self.model, Dress::Any, [x, y, z + HALF_M], self.post.heading);
        if self.task.is_none() {
            self.next = now + RETRY_MS;
        }
    }

    fn carry_on(&mut self, g: &mut impl Game, now: u64, ped: Entity, me: (Entity, [f32; 3], bool), after: bool, out: &mut Vec<Outgoing>) {
        // It takes some frames to have the weapon; a fall can put it away.
        if now >= self.hand_at && g.held_weapon(ped) != Some(self.weapon) {
            self.hand_at = now + HAND_EVERY_MS;
            if g.has_weapon(ped, self.weapon) {
                g.hold_weapon(ped, self.weapon);
            }
        }
        if self.net != 0 && self.hand != Some(after) {
            self.hand = Some(after);
            out.push(Outgoing::NodeOf { net: self.net, node: NODE_WEAPON, data: seventh_proto::weapon(self.weapon as u64, after) });
        }
        if after {
            self.back = None;
            let due = self.fights.is_none_or(|at| now.saturating_sub(at) >= ORDER_EVERY_MS);
            if due && (self.fights.is_none() || !g.fighting(ped)) {
                g.attack(ped, me.0);
            }
            if due {
                self.fights = Some(now);
            }
            if self.net != 0 && now >= self.shot_at && g.shooting(ped) {
                self.shot_at = now + SHOT_EVERY_MS;
                out.push(Outgoing::EventOf { net: self.net, event: EVENT_SHOOT, data: seventh_proto::shot(me.1) });
            }
            return;
        }
        if self.fights.take().is_some() {
            g.clear_tasks(ped);
        }
        let Some(at) = g.coords(ped) else { return };
        let off = flat(at, self.post.at);
        match self.back {
            None if off <= OFF_POST_M => {}
            Some(_) if off <= AT_POST_M => {
                self.back = None;
                g.clear_tasks(ped);
                g.set_heading(ped, self.post.heading);
            }
            Some((since, _)) if now.saturating_sub(since) >= WALK_MOST_MS => {
                self.back = None;
                let [x, y, z] = self.post.at;
                g.set_coords_no_offset(ped, [x, y, z + HALF_M]);
                g.set_heading(ped, self.post.heading);
            }
            Some((_, told)) if now.saturating_sub(told) < WALK_EVERY_MS => {}
            back => {
                self.back = Some((back.map_or(now, |b| b.0), now));
                g.go_to(ped, &Go { to: self.post.at, blend: 1.0, heading: Some(self.post.heading) });
            }
        }
    }
}
