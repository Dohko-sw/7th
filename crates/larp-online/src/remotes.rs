//! The other players' peds: one creation started per frame (the model requested first, without
//! blocking; the game takes some frames to make the ped), made passive, walked after its player
//! ([`crate::walk`]) or sat in the vehicle they are in ([`crate::cars`]), deleted when the player is
//! gone or has sent no pose for 5 s, created again when the game deleted the ped. Pure bookkeeping
//! over [`Game`].

use std::collections::BTreeMap;

use seventh_proto::{F_CLIMB, F_FALL, F_JUMP, Look, Model, Pose};

use crate::dress::{Dresser, needs_new};
use crate::engine::PedTask;
use crate::faces::Cast;
use crate::manner::Keeper;
use crate::natives::{As, Entity, Game};
use crate::walk::{Own, Walker};
use seventh_proto::roster::Manner;

/// A remote without a pose sample for this long has its ped removed.
pub const STALE_MS: u64 = 5_000;
/// After a refused creation, the next try.
const RETRY_MS: u64 = 3_000;
/// A model requested for this long and still not loaded is given up as bad; a face takes longer,
/// two people are read for it ([`crate::faces`]).
const MODEL_WAIT_MS: u64 = 25_000;
/// Between tries to put a ped in its seat; and the time a ped has to get out by itself.
const SEAT_EVERY_MS: u64 = 1_000;
const GET_OUT_MS: u64 = 2_000;
/// Getting in with the game's animation: from no farther than this, into nothing that moves, for
/// so long, and so long more once its player sits.
const ENTER_M: f32 = 12.0;
const MOVES_MPS: f32 = 1.0;
const ENTER_MS: u64 = 8_000;
const ENTER_MORE_MS: u64 = 2_000;
/// Its player began to get out, and is out by then.
const OUT_SOON_MS: u64 = 4_000;
/// How long the game's own reaction to a blow of the player's shows on a copy: as long as its
/// player's takes to come.
const STRUCK_MS: u64 = 200;
/// A copy that died here is made again this long after, if its player did not die of it.
const LOST_MS: u64 = 1_500;
/// Out of one faster than this: put where its player is, the game would wait for it to stop.
const JUMP_MPS: f32 = 4.0;

/// The order to aim: at this far ahead of the player, this high, or where they shot this long ago;
/// given again when that moved so far, not sooner than so, and in any case after so long (FasterMP's
/// numbers). It outlasts a short gap in the player's own aiming.
const AIM_M: f32 = 30.0;
const AIM_UP_M: f32 = 0.5;
const AIM_SHOT_MS: u64 = 1_000;
const AIM_MOVED_M: f32 = 1.5;
const AIM_EVERY_MS: u64 = 250;
const AIM_WALK_MS: u64 = 400;
const AIM_AGAIN_MS: u64 = 2_000;
const AIM_HELD_MS: u64 = 500;

/// Where a player sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// This game's vehicle; `None`: not here yet.
    pub car: Option<Entity>,
    pub seat: i8,
}

/// The way into this game's vehicle or out of theirs that a player began at `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub into: Option<(Entity, i8)>,
    pub out: bool,
    pub at: u64,
}

/// What the tick knows of one remote this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoteInfo {
    pub net: u16,
    /// Its APPEARANCE, if any.
    pub look: Option<Look>,
    pub manner: Manner,
    /// Where it is, as far as its last speed says, if it has samples.
    pub pose: Option<Pose>,
    /// In a vehicle.
    pub seat: Option<Seat>,
    pub way: Option<Way>,
    pub dead: bool,
    /// Not a player but one of the street's, made as this.
    pub npc: Option<Model>,
    /// A pose arrived within `STALE_MS`.
    pub fresh: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RemotePed {
    pub ped: Option<Entity>,
    /// The creation under way.
    pub task: Option<u32>,
    /// The model of the ped (or the one being requested).
    pub model: u64,
    /// The look it is made in and dressed in, unless it shows as the fallback.
    dresser: Option<Dresser>,
    manner: Keeper,
    walker: Walker,
    sits: Sits,
    /// The body that is held on some furniture ([`RemotePeds::resting`]).
    rests: Option<Entity>,
    /// The last [`Way`] seen.
    way_at: u64,
    /// Lies there dead.
    down: bool,
    /// How often it was made passive: what [`crate::fight`] did to it is then to be done again.
    pub(crate) passives: u32,
    /// The player here struck it: until its player's own bones tell how they took it, the game's
    /// reaction shows.
    struck: Option<u64>,
    /// It died here while its player lives.
    lost: Option<u64>,
    /// It was told to aim: when, where and at what pace; its player aimed last, and shot there.
    aims: Option<(u64, [f32; 3], f32)>,
    aimed: Option<u64>,
    shot: Option<(u64, [f32; 3])>,
    /// When the model request started.
    pub requested_at: Option<u64>,
    pub fails: u8,
    pub next_try: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Sits {
    #[default]
    No,
    /// Its vehicle is not here yet.
    Hidden,
    In { car: Entity, seat: i8, tried: u64 },
    /// Getting in as its player does, who sits since `sat`.
    Enters { car: Entity, seat: i8, since: u64, sat: Option<u64> },
    /// `told`: its player only begins to.
    Out { since: u64, told: bool },
}

/// Copies on their way out: out of sight at once, deleted a little later and few at a time. All
/// at once stops the game for a moment, and one can still be needed by who holds on to it.
#[derive(Debug, Default)]
pub(crate) struct Bin(std::collections::VecDeque<(Entity, u64)>);

const BIN_MS: u64 = 2_000;
const BIN_AT_ONCE: usize = 2;

impl Bin {
    pub(crate) fn add(&mut self, now: u64, e: Entity) {
        self.0.push_back((e, now));
    }

    pub(crate) fn due(&mut self, now: u64) -> impl Iterator<Item = Entity> {
        let n = self.0.iter().take(BIN_AT_ONCE).take_while(|b| now.saturating_sub(b.1) >= BIN_MS).count();
        self.0.drain(..n).map(|b| b.0)
    }
}

#[derive(Debug, Default)]
pub struct RemotePeds {
    peds: BTreeMap<u16, RemotePed>,
    /// Models the game would not make this session: players with them show as the fallback.
    bad_models: Vec<u64>,
    fallback: u64,
    /// Creations whose player left meanwhile: the ped is deleted once it is there.
    orphans: Vec<u32>,
    bin: Bin,
    /// Those whose own bones their copies show ([`crate::pose`]).
    pub(crate) posed: std::collections::BTreeSet<u16>,
    /// Those who sit or lie on the furniture of the home we are in.
    pub(crate) resting: std::collections::BTreeSet<u16>,
    /// Those who aim a gun.
    pub(crate) aiming: std::collections::BTreeSet<u16>,
    /// How long until their copies show what they did just now, in ms.
    pub(crate) lags: BTreeMap<u16, u32>,
    pub created: u32,
    pub recreated: u32,
    pub deleted: u32,
}

impl RemotePeds {
    pub fn new(fallback: u64) -> Self {
        RemotePeds { fallback, ..Default::default() }
    }

    /// The model for players without a usable one of their own.
    pub fn set_fallback(&mut self, model: u64) {
        self.fallback = model;
    }

    pub fn len(&self) -> usize {
        self.peds.values().filter(|p| p.ped.is_some()).count()
    }

    fn who(&self) -> &'static str {
        if self.fallback == 0 { "passer-by" } else { "player" }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, net: u16) -> Option<&RemotePed> {
        self.peds.get(&net)
    }

    pub fn bad_models(&self) -> &[u64] {
        &self.bad_models
    }

    /// The look to make, or none: the fallback model.
    fn look_for(&self, wanted: Option<Look>) -> Option<Look> {
        wanted.filter(|l| l.model != 0 && !self.bad_models.contains(&l.model))
    }

    /// Deletes every ped (leaving the server, a loading screen).
    pub fn clear(&mut self, g: &mut impl Game) {
        for (_, p) in std::mem::take(&mut self.peds) {
            self.orphans.extend(p.task);
            if let Some(e) = p.ped {
                g.delete_ped(e);
                self.deleted += 1;
            }
        }
    }

    /// One of the street that is this game's own from now on: who it is, their model, and where they
    /// sit. `None`: nobody is here yet.
    pub(crate) fn give_up(&mut self, now: u64, net: u16) -> Option<(Entity, u64, Option<(Entity, i8)>)> {
        let p = self.peds.remove(&net)?;
        self.orphans.extend(p.task);
        let sits = match p.sits {
            Sits::In { car, seat, .. } => Some((car, seat)),
            _ => None,
        };
        let ped = p.ped?;
        if !p.stands() {
            self.bin.add(now, ped);
            return None;
        }
        Some((ped, p.model, sits))
    }

    /// A creation nobody waits for any more.
    pub fn abandon(&mut self, ticket: u32) {
        self.orphans.push(ticket);
    }

    /// The creations nobody waits for any more: deleted as they come. Every frame, whatever the
    /// phase (a task must be asked until it is done).
    pub fn sweep(&mut self, g: &mut impl Game, now: u64) {
        self.bin.due(now).for_each(|e| g.delete_ped(e));
        self.orphans.retain(|&t| match g.poll_ped(t) {
            PedTask::Waiting => true,
            PedTask::Refused => false,
            PedTask::Done(e) => {
                g.delete_ped(e);
                false
            }
        });
    }

    /// One frame: removals, creations that are done, at most one new, then placement.
    pub fn update(&mut self, g: &mut impl Game, now: u64, remotes: &[RemoteInfo]) {
        // Gone from the server's list: the ped goes.
        let present: Vec<u16> = remotes.iter().map(|r| r.net).collect();
        let gone: Vec<u16> = self.peds.keys().copied().filter(|n| !present.contains(n)).collect();
        for net in gone {
            if let Some(p) = self.peds.remove(&net) {
                self.orphans.extend(p.task);
                if let Some(e) = p.ped {
                    if self.fallback == 0 {
                        // Of these there are many.
                        g.hide_body(e, true);
                        self.bin.add(now, e);
                    } else {
                        g.delete_ped(e);
                    }
                    self.deleted += 1;
                }
            }
        }
        // Silent for 5 s: the ped goes, the entry stays (it comes back with the next pose).
        for r in remotes.iter().filter(|r| !r.fresh) {
            if let Some(p) = self.peds.get_mut(&r.net)
                && let Some(e) = p.ped.take()
            {
                g.delete_ped(e);
                self.deleted += 1;
            }
        }
        // The game deleted one: create it again.
        for (net, p) in self.peds.iter_mut() {
            if let Some(e) = p.ped
                && !g.entity_exists(e)
            {
                tracing::info!("online: the game removed player {net}'s ped: creating it again");
                p.ped = None;
                p.next_try = now + 1000;
                self.recreated += 1;
            }
        }
        // Another look: on the same ped when it can be, else on a new one.
        for r in remotes {
            let Some(want) = self.look_for(r.look) else { continue };
            let Some(p) = self.peds.get_mut(&r.net) else { continue };
            match (&mut p.dresser, p.ped) {
                (Some(d), Some(_)) if *d.look() == want && !d.broken() => {}
                (Some(d), Some(_)) if !d.broken() && !needs_new(d.look(), &want) => d.change(want),
                (_, Some(e)) => {
                    g.delete_ped(e);
                    (p.ped, p.dresser) = (None, None);
                    self.deleted += 1;
                }
                _ => {}
            }
        }
        // Alive again: a new one.
        for r in remotes.iter().filter(|r| !r.dead) {
            let over = |p: &RemotePed| p.down || p.lost.is_some_and(|at| now.saturating_sub(at) >= LOST_MS);
            if let Some(p) = self.peds.get_mut(&r.net).filter(|p| over(p))
                && let Some(e) = p.ped.take()
            {
                g.delete_ped(e);
                (p.dresser, p.down, p.lost) = (None, false, None);
                self.deleted += 1;
            }
        }
        // The creations under way.
        let waiting: Vec<(u16, u32)> = self.peds.iter().filter_map(|(n, p)| p.task.map(|t| (*n, t))).collect();
        let who = self.who();
        for (net, ticket) in waiting {
            match g.poll_ped(ticket) {
                PedTask::Waiting => {}
                PedTask::Refused => self.refused(net, now),
                PedTask::Done(e) => {
                    g.make_passive(e);
                    // A player's stands, aims and fights as a player does.
                    if let Some(look) = self.peds.get(&net).and_then(|p| p.dresser.as_ref()).map(|d| d.look()) {
                        let own = g.ways_of(e).unwrap_or_default().interaction;
                        let (ways, personality) = crate::body::ways_for(look.man, own);
                        g.give_ways(e, ways, Some(personality));
                    }
                    self.created += 1;
                    if let Some(p) = self.peds.get_mut(&net) {
                        (p.ped, p.task, p.fails, p.requested_at) = (Some(e), None, 0, None);
                        (p.walker, p.sits, p.down) = Default::default();
                        (p.struck, p.lost, p.passives) = (None, None, p.passives.wrapping_add(1));
                        (p.aims, p.aimed, p.shot) = (None, None, None);
                        tracing::info!("online: {who} {net}'s ped created with model {:#018x}", p.model);
                    }
                }
            }
        }
        // One is dressed at a time.
        if let Some((e, d)) =
            self.peds.values_mut().filter_map(|p| Some((p.ped?, p.dresser.as_mut()?))).find(|(_, d)| !d.done())
        {
            d.step(g, e);
        }
        // One new creation per frame; the next one's face is prepared meanwhile.
        let started = |s: &Self| s.peds.values().filter(|p| p.task.is_some()).count();
        let before = started(self);
        let mut asked = 0;
        for r in remotes {
            let due = r.fresh
                && r.pose.is_some()
                && self.peds.get(&r.net).is_none_or(|p| p.ped.is_none() && p.task.is_none() && p.next_try <= now);
            if due {
                self.create(g, now, r);
                asked += 1;
                if asked == 2 || started(self) > before {
                    break;
                }
            }
        }
        // Placement.
        for r in remotes {
            let Some(p) = self.peds.get_mut(&r.net) else { continue };
            let (Some(e), Some(pose)) = (p.ped, r.pose) else { continue };
            let still = self.resting.contains(&r.net) && !r.dead && r.seat.is_none() && p.lost.is_none() && !p.reacts(now);
            let rests = p.rests(g, e, &pose, still);
            if r.dead {
                // Dead here already, or only to be made again.
                if !std::mem::replace(&mut p.down, true) && p.lost.is_none_or(|at| at == 0) {
                    g.kill(e);
                }
                continue;
            }
            if p.lost.is_some() {
                continue;
            }
            p.ways(g, now, e, r);
            if rests {
                // Where it is held.
            } else if p.seated(g, now, e, r.seat, &pose) && !p.reacts(now) {
                p.walk(g, now, e, &pose, self.posed.contains(&r.net), self.aiming.contains(&r.net));
            } else {
                p.aims = None;
            }
            if let Some(d) = &p.dresser {
                g.shape(now, e, &d.look().figure);
            }
            if r.npc.is_none() {
                p.manner.hold(g, now, e, r.manner);
            }
        }
    }

    /// This player shot there.
    pub(crate) fn shot(&mut self, net: u16, now: u64, to: [f32; 3]) {
        if let Some(p) = self.peds.get_mut(&net) {
            p.shot = Some((now, to));
        }
    }

    /// The player here struck this one's copy.
    pub(crate) fn struck(&mut self, net: u16, now: u64) {
        if let Some(p) = self.peds.get_mut(&net) {
            p.struck = Some(now);
        }
    }

    /// The copy died here: it lies there, and is made again if its player lives on.
    pub(crate) fn lost(&mut self, net: u16, now: u64) {
        if let Some(p) = self.peds.get_mut(&net) {
            p.lost.get_or_insert(now);
        }
    }

    /// Another copy at once in the place of this one.
    pub(crate) fn remake(&mut self, net: u16) {
        if let Some(p) = self.peds.get_mut(&net) {
            p.lost = Some(0);
        }
    }

    fn create_npc(&mut self, g: &mut impl Game, now: u64, net: u16, m: Model, pose: Pose) {
        let p = self.peds.entry(net).or_default();
        p.model = m.model;
        let since = *p.requested_at.get_or_insert(now);
        if g.request_model(m.model) {
            let look = if m.look == 0 { As::Any } else { As::Look(m.look) };
            p.task = g.start_ped(m.model, look, pose.pos, pose.heading);
        }
        // Refused, or it does not load: the street does without for a while.
        if p.task.is_none() && (g.request_model(m.model) || now.saturating_sub(since) >= MODEL_WAIT_MS) {
            (p.requested_at, p.next_try) = (None, now + RETRY_MS);
        }
    }

    fn create(&mut self, g: &mut impl Game, now: u64, r: &RemoteInfo) {
        if let (Some(m), Some(pose)) = (r.npc, r.pose) {
            return self.create_npc(g, now, r.net, m, pose);
        }
        let look = self.look_for(r.look);
        let model = look.map_or(self.fallback, |l| l.model);
        let entry = self.peds.entry(r.net).or_default();
        if entry.requested_at.is_none() || entry.model != model {
            entry.model = model;
            entry.requested_at = Some(now);
        }
        if look.is_none() && !g.request_model(model) {
            return self.waited(r.net, model, now);
        }
        let Some(pose) = r.pose else { return };
        let ticket = match look {
            None => g.start_ped(model, As::Any, pose.pos, pose.heading),
            Some(l) => match g.cast(now, &l, pose.pos, pose.heading) {
                Cast::Wait => return self.waited(r.net, model, now),
                Cast::Made { ticket, .. } => Some(ticket),
                Cast::Refused => None,
            },
        };
        match ticket {
            Some(ticket) => {
                if let Some(p) = self.peds.get_mut(&r.net) {
                    p.task = Some(ticket);
                    p.dresser = look.map(Dresser::new);
                }
            }
            None => self.refused(r.net, now),
        }
    }

    /// Not there yet: given up after a while.
    fn waited(&mut self, net: u16, model: u64, now: u64) {
        let Some(p) = self.peds.get_mut(&net) else { return };
        if now.saturating_sub(p.requested_at.unwrap_or(now)) >= MODEL_WAIT_MS {
            p.requested_at = None;
            self.give_up_model(net, model, now);
        }
    }

    /// The game would not make the ped: another model first, then again every 3 s.
    fn refused(&mut self, net: u16, now: u64) {
        let Some(p) = self.peds.get_mut(&net) else { return };
        p.fails = p.fails.saturating_add(1);
        p.requested_at = None;
        p.task = None;
        let model = p.model;
        if self.fallback == 0 {
            // One of the street's: again later, perhaps.
            p.next_try = now + RETRY_MS;
        } else if model != self.fallback {
            self.give_up_model(net, model, now);
        } else {
            p.next_try = now + RETRY_MS;
            if p.fails <= 3 || p.fails % 20 == 0 {
                tracing::info!("online: player {net}'s ped refused (try {}), again in 3 s", p.fails);
            }
        }
    }

    fn give_up_model(&mut self, net: u16, model: u64, now: u64) {
        if model != self.fallback && !self.bad_models.contains(&model) {
            self.bad_models.push(model);
            tracing::info!(
                "online: model {model:#018x} can't be made here: players with it show as {:#018x} (player {net} first)",
                self.fallback
            );
        } else if let Some(p) = self.peds.get_mut(&net) {
            p.next_try = now + RETRY_MS;
        }
    }
}

impl RemotePed {
    /// Whether it plays the game's own reaction to a blow of the player's.
    pub(crate) fn reacts(&self, now: u64) -> bool {
        self.struck.is_some_and(|at| now.saturating_sub(at) < STRUCK_MS)
    }

    /// Not while it gets in or out by the game's own animation: that one fits this game's door. Nor
    /// while it falls dead here, or reacts to a blow of the player's.
    pub(crate) fn takes_bones(&self, now: u64) -> bool {
        matches!(self.sits, Sits::No | Sits::In { .. }) && !self.reacts(now) && self.lost.is_none()
    }

    /// There for the player to see and touch, alive.
    pub(crate) fn stands(&self) -> bool {
        self.sits != Sits::Hidden && !self.down && self.lost.is_none()
    }

    /// Gets in or out when its player begins to, not when they are done.
    fn ways(&mut self, g: &mut impl Game, now: u64, ped: Entity, r: &RemoteInfo) {
        let Some(way) = r.way.filter(|w| w.at != self.way_at) else { return };
        self.way_at = way.at;
        match (way.into, self.sits) {
            (Some((car, seat)), Sits::No) if r.seat.is_none() => {
                let near = match (g.coords(ped), g.coords(car)) {
                    (Some(a), Some(b)) => apart(a, b) <= ENTER_M,
                    _ => false,
                };
                // Past someone at the wheel it would pull them out.
                let free = g.in_seat(car, seat as i32).is_none() && g.in_seat(car, -1).is_none();
                if near && free && speed(g, car) <= MOVES_MPS {
                    g.get_in(ped, car, seat as i32);
                    self.sits = Sits::Enters { car, seat, since: now, sat: None };
                }
            }
            (None, Sits::Enters { .. }) => {
                g.clear_tasks(ped);
                (self.sits, self.walker) = Default::default();
            }
            (None, Sits::In { car, .. }) if way.out && speed(g, car) <= JUMP_MPS => {
                g.get_out(ped);
                self.sits = Sits::Out { since: now, told: true };
            }
            _ => {}
        }
    }

    /// In or out of a vehicle; true: it goes on foot.
    fn seated(&mut self, g: &mut impl Game, now: u64, ped: Entity, want: Option<Seat>, pose: &Pose) -> bool {
        if self.sits == Sits::Hidden && want.is_none_or(|s| s.car.is_some()) {
            g.hide_body(ped, false);
            g.make_passive(ped);
            self.passives = self.passives.wrapping_add(1);
            self.sits = Sits::No;
        }
        match want {
            Some(Seat { car: None, .. }) => {
                if self.sits != Sits::Hidden {
                    g.hide_body(ped, true);
                    self.sits = Sits::Hidden;
                }
                g.set_coords_no_offset(ped, pose.pos);
                false
            }
            Some(Seat { car: Some(car), seat }) => {
                match self.sits {
                    Sits::Out { since, told: true } if now.saturating_sub(since) < OUT_SOON_MS => return false,
                    Sits::Enters { car: c, seat: s, since, sat } if (c, s) == (car, seat) => {
                        let sat = sat.unwrap_or(now);
                        let there = g.in_seat(car, seat as i32) == Some(ped);
                        if !there && now.saturating_sub(sat) < ENTER_MORE_MS && speed(g, car) <= MOVES_MPS {
                            self.sits = Sits::Enters { car, seat, since, sat: Some(sat) };
                            return false;
                        }
                    }
                    _ => {}
                }
                let due = match self.sits {
                    Sits::In { car: c, seat: s, tried } if (c, s) == (car, seat) => now.saturating_sub(tried) >= SEAT_EVERY_MS,
                    _ => true,
                };
                if due {
                    if g.in_seat(car, seat as i32) != Some(ped) {
                        g.put_in_seat(ped, car, seat as i32);
                    }
                    self.sits = Sits::In { car, seat, tried: now };
                    self.walker = Walker::default();
                }
                false
            }
            None => match self.sits {
                Sits::Enters { car, since, .. } => {
                    let left = g.coords(car).is_none_or(|p| apart(p, pose.pos) > ENTER_M);
                    if left || now.saturating_sub(since) >= ENTER_MS {
                        g.clear_tasks(ped);
                        self.sits = Sits::No;
                    }
                    self.sits == Sits::No
                }
                Sits::In { car, .. } if speed(g, car) > JUMP_MPS => {
                    g.clear_tasks(ped);
                    g.set_coords_no_offset(ped, pose.pos);
                    self.sits = Sits::No;
                    true
                }
                Sits::In { .. } => {
                    g.get_out(ped);
                    self.sits = Sits::Out { since: now, told: false };
                    false
                }
                Sits::Out { told: true, .. } if g.vehicle_of(ped).is_some() => {
                    self.sits = Sits::Out { since: now, told: false };
                    false
                }
                Sits::Out { since, .. } if g.vehicle_of(ped).is_some() => {
                    if now.saturating_sub(since) < GET_OUT_MS {
                        return false;
                    }
                    g.clear_tasks(ped);
                    g.set_coords_no_offset(ped, pose.pos);
                    self.sits = Sits::No;
                    true
                }
                _ => {
                    self.sits = Sits::No;
                    true
                }
            },
        }
    }

    /// Without their bones, one who aims is told to. Whether it aims.
    fn aim(&mut self, g: &mut impl Game, now: u64, ped: Entity, pose: &Pose, posed: bool, aims: bool) -> bool {
        if posed {
            self.aimed = None;
        } else if aims {
            self.aimed = Some(now);
        }
        let air = pose.flags & (F_JUMP | F_FALL | F_CLIMB) != 0;
        if air || self.aimed.is_none_or(|at| now.saturating_sub(at) >= AIM_HELD_MS) {
            if self.aims.take().is_some() {
                g.clear_tasks(ped);
                self.walker = Walker::default();
            }
            return false;
        }
        let (sin, cos) = pose.heading.sin_cos();
        let ahead = [pose.pos[0] - sin * AIM_M, pose.pos[1] + cos * AIM_M, pose.pos[2] + AIM_UP_M];
        let at = self.shot.filter(|s| now.saturating_sub(s.0) < AIM_SHOT_MS).map_or(ahead, |s| s.1);
        let speed = pose.vel[0].hypot(pose.vel[1]);
        let pace = match speed {
            v if v <= 0.35 || !v.is_finite() => 0.0,
            v if v <= 2.6 => 1.0,
            v if v <= 5.5 => 2.0,
            _ => 3.0,
        };
        let again = self.aims.is_none_or(|(when, was, went)| {
            let age = now.saturating_sub(when);
            let turned = apart(was, at) > AIM_MOVED_M || went != pace || pace > 0.0 && age >= AIM_WALK_MS;
            age >= AIM_AGAIN_MS || turned && age >= AIM_EVERY_MS
        });
        if again {
            let on = if pace > 0.0 { (speed * 0.75).max(1.5) / speed } else { 0.0 };
            let to = [pose.pos[0] + pose.vel[0] * on, pose.pos[1] + pose.vel[1] * on, pose.pos[2]];
            g.aim_at(ped, to, at, pace);
            self.aims = Some((now, at, pace));
        }
        true
    }

    /// On a seat or a bed: held where the player is, for there is no floor under it, and things there
    /// would push it away. Whether it is.
    fn rests(&mut self, g: &mut impl Game, ped: Entity, pose: &Pose, on: bool) -> bool {
        if self.rests.is_some_and(|e| !on || e != ped) {
            self.rests = None;
            g.freeze(ped, false);
            self.walker = Walker::default();
        }
        if !on {
            return false;
        }
        if self.rests.is_none() {
            self.rests = Some(ped);
            self.aims = None;
            g.clear_tasks(ped);
            g.freeze(ped, true);
        }
        if g.coords(ped).is_some_and(|at| apart(at, pose.pos) > 0.005) {
            g.hold_at(ped, pose.pos);
        }
        g.set_heading(ped, pose.heading);
        true
    }

    /// `posed`: its bones are the player's, so it is where they are to the centimetre, or its feet
    /// would slide; the order to walk goes on for what the game makes of it (steps, sounds).
    fn walk(&mut self, g: &mut impl Game, now: u64, ped: Entity, pose: &Pose, posed: bool, aims: bool) {
        let (Some(pos), Some(heading)) = (g.coords(ped), g.heading(ped)) else { return };
        let mut act = self.walker.step(now, Own { pos, heading }, pose);
        if self.aim(g, now, ped, pose, posed, aims) {
            (act.go, act.blend) = (None, None);
            act.heading = Some(pose.heading);
        }
        if let Some(p) = act.place {
            g.set_coords_no_offset(ped, p);
        } else if let Some(to) = if posed { beside(pos, pose) } else { act.nudge } {
            g.nudge(ped, to);
        }
        if let Some(h) = act.heading.or(posed.then_some(pose.heading)) {
            g.set_heading(ped, h);
        }
        if let Some(v) = act.velocity {
            g.set_velocity(ped, v);
        }
        if act.jump {
            g.jump(ped);
        }
        if let Some(go) = &act.go {
            g.go_to(ped, go);
        }
        if let Some(b) = act.blend {
            g.hold_pace(ped, b);
        }
    }
}

/// Where a ped that is there already is put; the ground under its feet is this game's, unless the
/// player left it.
const FLOOR_M: f32 = 0.25;
/// Further off than that, as when the bones begin, it gets there over some frames.
const CLOSE_M: f32 = 0.5;
const CLOSER: f32 = 0.25;

fn beside(pos: [f32; 3], pose: &Pose) -> Option<[f32; 3]> {
    let air = pose.flags & (F_JUMP | F_FALL | F_CLIMB) != 0;
    let z = if air || (pose.pos[2] - pos[2]).abs() > FLOOR_M { pose.pos[2] } else { pos[2] };
    let to = [pose.pos[0], pose.pos[1], z];
    let part = if apart(to, pos) > CLOSE_M { CLOSER } else { 1.0 };
    let to: [f32; 3] = std::array::from_fn(|k| pos[k] + (to[k] - pos[k]) * part);
    to.iter().zip(&pos).any(|(a, b)| (a - b).abs() > 0.005).then_some(to)
}

fn speed(g: &mut impl Game, car: Entity) -> f32 {
    g.velocity(car).unwrap_or_default().iter().map(|v| v * v).sum::<f32>().sqrt()
}

pub(crate) fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
pub(crate) mod fake {
    //! A game that remembers what was asked of it.

    use crate::condition::Change;
    use seventh_proto::condition::Condition;
    use std::collections::{BTreeMap, BTreeSet};

    use crate::clothes::{Drawn, joaat};
    use crate::engine::PedTask;
    use crate::faces::Cast;
    use crate::menu::{Feed, Wish};
    use crate::natives::{As, Entity, Gait, Game, Shot};
    use crate::pedals::Running;
    use seventh_proto::{Drive, Look};

    #[derive(Debug, Default)]
    pub(crate) struct FakeGame {
        pub presets: BTreeMap<Entity, u32>,
        pub aircraft: std::collections::BTreeSet<u64>,
        pub cinema: bool,
        /// How high the whole map is, from afar.
        pub far: Option<f32>,
        pub paints: BTreeMap<Entity, [u32; 2]>,
        /// Another variant is not put on.
        pub keeps_colours: bool,
        pub(crate) player: Option<Entity>,
        /// Who sits where, and what the player is getting into.
        pub(crate) seated: BTreeMap<Entity, (Entity, i32)>,
        pub(crate) getting_in: Option<(Option<Entity>, i32)>,
        pub(crate) conditions: BTreeMap<Entity, Condition>,
        pub(crate) changed: Vec<Change>,
        pub(crate) pulling: bool,
        pub(crate) buttons: Vec<u32>,
        pub(crate) rising: bool,
        pub(crate) only: BTreeMap<Entity, Entity>,
        /// Locks of doors, cars that ask for a key, and engines that are off.
        pub(crate) locks: BTreeMap<Entity, i32>,
        pub(crate) keyed: BTreeSet<Entity>,
        pub(crate) stalled: BTreeSet<Entity>,
        /// The game's own street, and what was asked of it.
        pub(crate) street: Vec<crate::crowd::Near>,
        pub(crate) emptied: Vec<([f32; 3], f32, Vec<Entity>)>,
        pub(crate) filled: Vec<f32>,
        pub(crate) let_go: Vec<Entity>,
        pub(crate) rotations: BTreeMap<Entity, [f32; 3]>,
        pub(crate) velocities: BTreeMap<Entity, [f32; 3]>,
        pub(crate) frame: u32,
        pub(crate) thread: u32,
        pub(crate) loading: bool,
        pub(crate) faded: bool,
        pub(crate) existing: BTreeSet<Entity>,
        pub(crate) coords: BTreeMap<Entity, [f32; 3]>,
        pub(crate) headings: BTreeMap<Entity, f32>,
        pub(crate) gait: Gait,
        pub(crate) walks_loaded: bool,
        pub(crate) manners: (Option<Vec<u32>>, Option<Vec<u32>>),
        pub(crate) manner: crate::manner::Now,
        /// Models that load (others never do).
        pub(crate) loaded_models: BTreeSet<u64>,
        /// Models the creation refuses.
        pub(crate) refused_models: BTreeSet<u64>,
        pub(crate) next_handle: u64,
        /// What objects are made of, for lines that meet them: boxes from a model's own point.
        pub(crate) built: BTreeMap<u64, Vec<[[f32; 3]; 2]>>,
        /// Lines cast to meet them.
        pub(crate) touches: u32,
        pub(crate) scripts: Vec<(u32, u32)>,
        /// Everything called, in order: a name and a few numbers.
        pub(crate) log: Vec<String>,
        pub(crate) teleports: u32,
        pub(crate) set_coords: u32,
        pub(crate) created: Vec<Entity>,
        /// Who was sent after whom.
        pub(crate) attacks: Vec<(Entity, Entity)>,
        pub(crate) deleted: Vec<Entity>,
        /// Threads told to end; they go when the test takes them out of `scripts`.
        pub(crate) exits: Vec<u32>,
        pub(crate) gate: bool,
        pub(crate) pause_held: bool,
        /// Nothing can be taken by hand.
        pub(crate) hands_off: bool,
        /// Frames the one player's things were kept off.
        pub(crate) solo_off: u64,
        pub(crate) models: BTreeMap<Entity, u64>,
        pub(crate) unknown_models: BTreeSet<u64>,
        pub(crate) dead: bool,
        pub(crate) hidden: Vec<(Entity, bool)>,
        /// Those not seen, held in place, and that nothing hurts; the frames the player was kept
        /// still, and the point on the map.
        pub(crate) unseen_peds: BTreeSet<Entity>,
        pub(crate) frozen: BTreeSet<Entity>,
        pub(crate) spared: BTreeSet<Entity>,
        pub(crate) stills: u32,
        pub(crate) waypoint: Option<[f32; 2]>,
        /// The race checkpoints that are there, with their flag; or the game has none to give.
        pub(crate) checkpoints: BTreeMap<i32, ([f32; 3], bool)>,
        pub(crate) no_checkpoints: bool,
        pub(crate) kept_aboard: u32,
        pub(crate) map_up: bool,
        pub(crate) map_wish: bool,
        pub(crate) maps_opened: u32,
        pub(crate) upkeeps: u32,
        /// Frames a creation takes, and those under way: (ticket, polls left, ped).
        pub(crate) making_takes: u32,
        making: Vec<(u32, u32, Entity)>,
        /// The objects in their place, solid or not, and the lights drawn.
        pub(crate) placed: BTreeMap<Entity, bool>,
        pub(crate) unseen: BTreeSet<Entity>,
        pub(crate) lights: Vec<([f32; 3], f32)>,
        /// How much of each object is seen, once told.
        pub(crate) alphas: BTreeMap<Entity, u8>,
        pub(crate) clock: Option<(i32, i32)>,
        pub(crate) clock_held: bool,
        pub(crate) indoors: bool,
        /// The two weathers and the part, and a game that knows one at a time only.
        pub sky: (u32, u32, f32),
        pub no_mix: bool,
        pub on_map: Vec<crate::whereabouts::Seen>,
        pub(crate) no_wanted: u32,
        /// Whom a weapon of theirs was made to fire, and where; whether it does.
        pub(crate) fired: Vec<(Entity, [f32; 3])>,
        pub(crate) copies_fire: bool,
        pub(crate) untracked: u32,
        pub(crate) facts: crate::deeds::Facts,
        pub(crate) shooting: bool,
        pub(crate) ways: BTreeMap<Entity, crate::natives::Ways>,
        pub(crate) personalities: BTreeMap<Entity, u32>,
        /// Who was told to aim: on the way where, at what, at what pace.
        pub(crate) aims: Vec<(Entity, [f32; 3], [f32; 3], f32)>,
        pub(crate) cams_off: u32,
        pub(crate) faded_in: bool,
        /// The game timer stops while this is set; `unpause` clears it.
        pub(crate) paused: bool,
        timer: u32,
        pub(crate) unpaused: u32,
        pub(crate) cleared_tasks: u32,
        pub(crate) unfrozen: u32,
        pub(crate) kept_running: Vec<u32>,
        /// What each ped wears; the pieces the game knows and their categories; those among them
        /// that never show.
        pub(crate) drawn: BTreeMap<Entity, Vec<Drawn>>,
        pub(crate) wearable: BTreeMap<u32, u32>,
        pub(crate) never_lands: BTreeSet<u32>,
        /// Looks made again as a whole, and the pieces that drops.
        pub(crate) builds: u32,
        pub(crate) build_drops: BTreeSet<u32>,
        /// The look every ped is made in.
        pub(crate) preset: u32,
        /// What people of a model are drawn with; what each ped was made in.
        pub(crate) people: BTreeMap<u64, Vec<Drawn>>,
        pub(crate) made_as: Vec<(u64, As)>,
        /// People whose face does not go on the body.
        pub(crate) faceless: BTreeSet<u64>,
        pub(crate) shapes: BTreeMap<Entity, [i8; seventh_proto::look::FIGURES]>,
        /// Pieces no catalogue has, looks put together, and those given back.
        pub(crate) unknown_pieces: BTreeSet<u32>,
        pub(crate) looks_made: Vec<Vec<(u32, u32)>>,
        pub(crate) looks_back: Vec<u32>,
        pub(crate) shot: Option<Shot>,
        pub(crate) money: Option<i64>,
        pub(crate) money_stuck: bool,
        /// The game's places with a service, the weapons had and their rounds, the one in hand; and
        /// whether what a shop asks for never comes.
        pub(crate) spots: Vec<crate::atlas::Spot>,
        pub(crate) weapons: BTreeMap<u32, i32>,
        /// The rest of the inventory, and what the weapons' rounds are counted as.
        pub(crate) bag: Option<crate::bag::Bag>,
        pub(crate) ammo: BTreeMap<u32, u32>,
        /// The game's own interface shows.
        pub(crate) hud: bool,
        /// The ground everywhere, and whether everything stands behind something.
        pub(crate) ground: Option<f32>,
        pub(crate) walled: bool,
        /// Something on it between two x, this high.
        pub(crate) counter: Option<(f32, f32, f32)>,
        pub(crate) machines: Vec<[f32; 3]>,
        pub(crate) in_hand: Option<u32>,
        pub(crate) aiming: bool,
        /// What a copy of someone has in hand, and where bodies have their skeletons.
        pub(crate) copies_hold: BTreeMap<Entity, u32>,
        /// What they hold cannot be taken from their hands.
        pub(crate) hands_shut: bool,
        /// What a hand held.
        pub(crate) from_hand: BTreeSet<Entity>,
        /// The parts of the weapons we made go on them, and what was put on.
        pub(crate) parts_go_on: bool,
        pub(crate) parts: BTreeMap<Entity, Vec<u32>>,
        /// The thing in the player's hand or in someone's, and the parts such things are made of.
        pub(crate) things: BTreeMap<Entity, Entity>,
        pub(crate) made: BTreeMap<Entity, Vec<u32>>,
        /// The program of the place they are at, and whether one that is started is there.
        pub(crate) program: Option<crate::gunshop::Program>,
        pub(crate) programs_start: bool,
        pub(crate) skeletons: BTreeMap<Entity, usize>,
        pub(crate) nothing_comes: bool,
        /// Weapons that take no round: with one they are not given.
        pub(crate) take_no_round: BTreeSet<u32>,
        /// Of those whose health is known: what they have, and the most.
        pub(crate) health: BTreeMap<Entity, (i32, i32)>,
        /// Copies that can be fought, and what a new one may have (0: it is not known).
        pub(crate) fair: BTreeSet<Entity>,
        pub(crate) new_health: i32,
        pub(crate) swings: bool,
        pub(crate) harms: BTreeSet<(Entity, Entity)>,
        pub(crate) view: Option<([f32; 3], [f32; 3])>,
        pub(crate) shots: Vec<(Entity, [f32; 3], [f32; 3], u32)>,
        pub(crate) shielded: bool,
        pub(crate) lies: bool,
        /// What the player's armour takes of the next hurts, and the health the game leaves out.
        pub(crate) armour: f32,
        pub(crate) spares: i32,
        /// The last feed of the menu, how often it was fed, and what it answers.
        pub(crate) fed: Option<Feed>,
        pub(crate) wish: Wish,
        /// What each vehicle is driven with, what its copies are, and how each is moved.
        pub(crate) pedals: BTreeMap<Entity, Drive>,
        pub(crate) pressed: BTreeMap<Entity, Drive>,
        pub(crate) spins: BTreeMap<Entity, f32>,
        pub(crate) no_spin: bool,
        pub(crate) woken: Vec<(Entity, f32)>,
        /// What each truck pulls.
        pub(crate) hitched: BTreeMap<Entity, Entity>,
        pub(crate) through: BTreeSet<(Entity, Entity)>,
        pub(crate) seated_fast: BTreeSet<Entity>,
        pub(crate) whole: BTreeSet<Entity>,
        /// Who is held still, who goes through things, and what is played: a scenario (with where
        /// it was asked for) or a clip.
        pub(crate) soft: BTreeSet<Entity>,
        pub(crate) scenarios: BTreeMap<Entity, (u32, Option<[f32; 3]>)>,
        pub(crate) clips: BTreeSet<Entity>,
        /// Those that do not start: at a place, on the spot; and the bones one who plays has, from
        /// their middle and as they look to the north.
        pub(crate) no_scenario: [bool; 2],
        pub(crate) bones: BTreeMap<u16, [f32; 3]>,
        pub(crate) standing: BTreeMap<u16, [f32; 3]>,
        pub(crate) female: bool,
        pub(crate) wet: bool,
        pub(crate) washed: u32,
        pub(crate) sizes: BTreeMap<u64, ([f32; 3], [f32; 3])>,
        /// The doors of the world, what each was last asked to be, and how often one was.
        pub map_doors: Vec<crate::natives::MapDoor>,
        /// The map's interiors, and those that are loaded when one stands within 50 m.
        pub interiors: Vec<(crate::house::Interior, Option<crate::house::Inside>)>,
        pub bolted: Vec<(u64, Option<bool>)>,
    }

    impl FakeGame {
        pub(crate) fn add_vehicle(&mut self, e: Entity, model: u64, at: [f32; 3]) {
            self.existing.insert(e);
            self.models.insert(e, model);
            self.coords.insert(e, at);
            self.rotations.insert(e, [0.0; 3]);
            self.headings.insert(e, 0.0);
        }

        pub(crate) fn in_world() -> FakeGame {
            let player = [0x5EED, 1];
            let mut g = FakeGame {
                player: Some(player),
                frame: 1,
                thread: 42,
                next_handle: 100,
                faded_in: true,
                hud: true,
                ..Default::default()
            };
            g.existing.insert(player);
            g.coords.insert(player, [0.0, 0.0, 10.0]);
            g.headings.insert(player, 0.0);
            g
        }
    }

    fn put(set: &mut BTreeSet<Entity>, e: Entity, on: bool) {
        if on {
            set.insert(e);
        } else {
            set.remove(&e);
        }
    }

    impl Game for FakeGame {
        fn player_ped(&mut self) -> Option<Entity> {
            self.player
        }
        fn frame_count(&mut self) -> Option<u32> {
            Some(self.frame)
        }
        fn this_thread(&mut self) -> Option<u32> {
            Some(self.thread)
        }
        fn loading_screen(&mut self) -> bool {
            self.loading
        }
        fn screen_faded_out(&mut self) -> bool {
            self.faded
        }
        fn screen_faded_in(&mut self) -> bool {
            self.faded_in && !self.faded
        }
        fn money(&mut self) -> Option<i64> {
            self.money
        }
        fn change_money(&mut self, by: i64) {
            if let Some(m) = self.money.as_mut().filter(|_| !self.money_stuck) {
                *m += by;
            }
        }
        fn show_money(&mut self) {}
        fn game_timer(&mut self) -> Option<u32> {
            if !self.paused {
                self.timer = self.frame.wrapping_mul(16);
            }
            Some(self.timer)
        }
        fn unpause(&mut self) {
            self.unpaused += 1;
            self.paused = false;
        }
        fn clear_tasks(&mut self, ped: Entity) {
            self.cleared_tasks += 1;
            self.end_scenario(ped);
        }
        fn freeze(&mut self, ped: Entity, on: bool) {
            self.unfrozen += !on as u32;
            put(&mut self.frozen, ped, on);
        }
        fn scenario(&mut self, ped: Entity, hash: u32, at: Option<([f32; 3], f32)>, _seated: bool) {
            self.end_scenario(ped);
            if !self.no_scenario[at.is_none() as usize] {
                self.scenarios.insert(ped, (hash, at.map(|a| a.0)));
            }
        }
        fn in_scenario(&mut self, ped: Entity, hash: u32) -> bool {
            self.scenarios.get(&ped).is_some_and(|s| s.0 == hash)
        }
        fn play_clip(&mut self, ped: Entity, _dict: &str, _clip: &str) -> bool {
            self.clips.insert(ped);
            true
        }
        fn end_scenario(&mut self, ped: Entity) {
            self.scenarios.remove(&ped);
            self.clips.remove(&ped);
        }
        fn solid(&mut self, ped: Entity, on: bool) {
            if on {
                self.soft.remove(&ped);
            } else {
                self.soft.insert(ped);
            }
        }
        fn bone(&mut self, ped: Entity, tag: u16) -> Option<[f32; 3]> {
            let plays = self.scenarios.contains_key(&ped) || self.clips.contains(&ped);
            let b = *if plays { &self.bones } else { &self.standing }.get(&tag)?;
            let (at, (sin, cos)) = (*self.coords.get(&ped)?, self.headings.get(&ped)?.sin_cos());
            Some([at[0] + b[0] * cos - b[1] * sin, at[1] + b[0] * sin + b[1] * cos, at[2] + b[2]])
        }
        fn is_male(&mut self, _ped: Entity) -> bool {
            !self.female
        }
        fn wet(&mut self, _ped: Entity, on: bool) {
            self.wet = on;
        }
        fn wash(&mut self, _ped: Entity) {
            self.washed += 1;
        }
        fn model_size(&mut self, model: u64) -> Option<([f32; 3], [f32; 3])> {
            self.sizes.get(&model).copied()
        }
        fn map_doors(&mut self, here: [f32; 3], reach: f32) -> Option<Vec<crate::natives::MapDoor>> {
            let far = |d: &crate::natives::MapDoor| (0..3).map(|k| (d.at[k] - here[k]).powi(2)).sum::<f32>().sqrt();
            Some(self.map_doors.iter().filter(|d| far(d) <= reach).copied().collect())
        }
        fn interiors(&mut self) -> Option<Vec<crate::house::Interior>> {
            Some(self.interiors.iter().map(|i| i.0).collect())
        }
        fn interior(&mut self, of: &crate::house::Interior) -> Option<crate::house::Inside> {
            let here = self.player.and_then(|p| self.coords.get(&p).copied())?;
            let near = (here[0] - of.at[0]).hypot(here[1] - of.at[1]) < 50.0;
            self.interiors.iter().find(|i| near && i.0 == *of).and_then(|i| i.1.clone())
        }
        fn set_map_door(&mut self, door: u64, locked: Option<bool>) {
            use crate::natives::MapDoor;
            self.bolted.push((door, locked));
            if let Some(d) = self.map_doors.iter_mut().find(|d| d.id == door) {
                d.flags = if locked == Some(true) { MapDoor::LOCKED | MapDoor::STILL } else { 0 };
            }
        }
        fn keep_this_script_running(&mut self) {
            self.kept_running.push(self.thread);
        }
        fn entity_exists(&mut self, e: Entity) -> bool {
            self.existing.contains(&e)
        }
        fn coords(&mut self, e: Entity) -> Option<[f32; 3]> {
            self.coords.get(&e).copied()
        }
        fn heading(&mut self, e: Entity) -> Option<f32> {
            self.headings.get(&e).copied()
        }
        fn set_coords_no_offset(&mut self, e: Entity, pos: [f32; 3]) {
            self.set_coords += 1;
            self.coords.insert(e, pos);
            self.log.push(format!("coords {e:?} {pos:?}"));
        }
        fn set_heading(&mut self, e: Entity, heading: f32) {
            self.headings.insert(e, heading);
        }
        fn set_velocity(&mut self, e: Entity, vel: [f32; 3]) {
            self.log.push(format!("vel {e:?} {vel:?}"));
            self.velocities.insert(e, vel);
        }
        fn velocity(&mut self, e: Entity) -> Option<[f32; 3]> {
            self.velocities.get(&e).copied()
        }
        fn rotation(&mut self, e: Entity) -> Option<[f32; 3]> {
            self.rotations.get(&e).copied()
        }
        fn set_rotation(&mut self, e: Entity, rot: [f32; 3]) {
            self.rotations.insert(e, rot);
        }
        fn go_to(&mut self, ped: Entity, go: &crate::walk::Go) {
            self.log.push(format!("go {ped:?} {:?}", go.to));
        }
        fn hold_pace(&mut self, _ped: Entity, _blend: f32) {}
        fn jump(&mut self, ped: Entity) {
            self.log.push(format!("jump {ped:?}"));
        }
        fn start_vehicle(&mut self, model: u64, pos: [f32; 3], _heading: f32) -> Option<u32> {
            if self.refused_models.contains(&model) {
                return None;
            }
            self.next_handle += 1;
            let e = [self.next_handle, 0];
            self.add_vehicle(e, model, pos);
            self.making.push((self.next_handle as u32, self.making_takes, e));
            Some(self.next_handle as u32)
        }
        fn keep_vehicle(&mut self, vehicle: Entity, copy: bool) {
            if copy {
                self.whole.insert(vehicle);
            } else {
                self.whole.remove(&vehicle);
                self.pressed.remove(&vehicle);
            }
        }
        fn pedals(&mut self, vehicle: Entity) -> Option<Drive> {
            self.pedals.get(&vehicle).copied()
        }
        fn press(&mut self, vehicle: Entity, drive: Option<Drive>) {
            match drive {
                Some(d) => self.pressed.insert(vehicle, d),
                None => self.pressed.remove(&vehicle),
            };
        }
        fn running(&mut self, vehicle: Entity) -> Option<Running> {
            self.pressed.get(&vehicle).map(|&drive| Running { drive, wheels: Some(50.0) })
        }
        fn spin(&mut self, vehicle: Entity, turn: f32) -> bool {
            self.spins.insert(vehicle, turn);
            !self.no_spin
        }
        fn wake(&mut self, vehicle: Entity, speed: f32) {
            self.woken.push((vehicle, speed));
        }
        fn trailer_of(&mut self, truck: Entity) -> Option<Entity> {
            self.hitched.get(&truck).copied()
        }
        fn hitch(&mut self, truck: Entity, trailer: Entity, reach: f32) {
            let far = |g: &Self| Some((0..3).map(|k| (g.coords[&truck][k] - g.coords[&trailer][k]).powi(2)).sum::<f32>().sqrt());
            // The hitch is this far behind the middle of one, and ahead of the other's.
            if far(self).is_some_and(|m| m <= reach + 9.0) {
                self.hitched.entry(truck).or_insert(trailer);
            }
        }
        fn unhitch(&mut self, truck: Entity) {
            self.hitched.remove(&truck);
        }
        fn pass_through(&mut self, a: Entity, b: Entity, on: bool) {
            if on {
                self.through.insert((a, b));
            } else {
                self.through.remove(&(a, b));
            }
        }
        fn keep_seated(&mut self, ped: Entity, on: bool) {
            if on {
                self.seated_fast.insert(ped);
            } else {
                self.seated_fast.remove(&ped);
            }
        }
        fn hide_vehicle(&mut self, vehicle: Entity, hide: bool) {
            self.hidden.push((vehicle, hide));
        }
        fn streets(&mut self, _around: [f32; 3], _radius: f32) -> Option<Vec<crate::crowd::Near>> {
            Some(self.street.clone())
        }
        fn is_aircraft(&mut self, model: u64) -> bool {
            self.aircraft.contains(&model)
        }
        fn cinema(&mut self) -> bool {
            self.cinema
        }
        fn empty_streets(&mut self, around: [f32; 3], radius: f32, keep: &[Entity]) {
            self.emptied.push((around, radius, keep.to_vec()));
        }
        fn fill_streets(&mut self, share: f32) {
            self.filled.push(share);
        }
        fn preset(&mut self, vehicle: Entity) -> Option<u32> {
            Some(self.presets.get(&vehicle).copied().unwrap_or(6))
        }
        fn paint(&mut self, vehicle: Entity) -> Option<[u32; 2]> {
            Some(self.paints.get(&vehicle).copied().unwrap_or_default())
        }
        fn apply_paint(&mut self, vehicle: Entity, paint: [u32; 2]) -> bool {
            self.log.push(format!("paint {vehicle:?} {paint:?}"));
            self.paints.insert(vehicle, paint);
            true
        }
        fn apply_preset(&mut self, vehicle: Entity, preset: u32) -> bool {
            self.log.push(format!("preset {vehicle:?} {preset}"));
            if !self.keeps_colours {
                self.presets.insert(vehicle, preset);
            }
            true
        }
        fn kill(&mut self, ped: Entity) {
            self.log.push(format!("kill {ped:?}"));
            if let Some(h) = self.health.get_mut(&ped) {
                h.0 = 0;
            }
        }
        fn delete_vehicle(&mut self, vehicle: Entity) {
            self.existing.remove(&vehicle);
            self.deleted.push(vehicle);
        }
        fn let_go(&mut self, e: Entity) {
            self.let_go.push(e);
            self.whole.remove(&e);
            self.pressed.remove(&e);
        }
        fn engine_on(&mut self, vehicle: Entity) {
            self.log.push(format!("engine {vehicle:?}"));
        }
        fn engine_waits(&mut self, vehicle: Entity) -> Option<bool> {
            Some(self.stalled.contains(&vehicle))
        }
        fn door_lock(&mut self, vehicle: Entity) -> Option<i32> {
            self.locks.get(&vehicle).copied()
        }
        fn set_door_lock(&mut self, vehicle: Entity, lock: i32) {
            self.locks.insert(vehicle, lock);
        }
        fn needs_key(&mut self, vehicle: Entity) -> Option<bool> {
            Some(self.keyed.contains(&vehicle))
        }
        fn free_key(&mut self, vehicle: Entity) {
            self.keyed.remove(&vehicle);
        }
        fn condition(&mut self, vehicle: Entity, _open: u8, _me: Option<Entity>) -> Option<Condition> {
            Some(self.conditions.get(&vehicle).copied().unwrap_or_default())
        }
        fn change(&mut self, _vehicle: Entity, what: Change) {
            self.changed.push(what);
        }
        fn free_lights(&mut self, _vehicle: Entity) {}
        fn on_wheels(&mut self, _vehicle: Entity) -> bool {
            true
        }
        fn vehicle_of(&mut self, ped: Entity) -> Option<Entity> {
            self.seated.get(&ped).map(|s| s.0)
        }
        fn in_seat(&mut self, vehicle: Entity, seat: i32) -> Option<Entity> {
            self.seated.iter().find(|s| *s.1 == (vehicle, seat)).map(|s| *s.0)
        }
        fn seats(&mut self, _vehicle: Entity) -> i32 {
            3
        }
        fn put_in_seat(&mut self, ped: Entity, vehicle: Entity, seat: i32) {
            self.seated.insert(ped, (vehicle, seat));
        }
        fn get_in(&mut self, ped: Entity, vehicle: Entity, seat: i32) {
            self.log.push(format!("get in {ped:?} {vehicle:?} {seat}"));
        }
        fn get_out(&mut self, ped: Entity) {
            self.log.push(format!("get out {ped:?}"));
        }
        fn boarding(&mut self, _ped: Entity) -> Option<(Option<Entity>, i32)> {
            self.getting_in
        }
        fn sitting(&mut self, ped: Entity) -> bool {
            self.seated.contains_key(&ped) && !self.rising
        }
        fn pulls(&mut self, _ped: Entity, _seated: bool) -> bool {
            self.pulling
        }
        fn leave(&mut self, _ped: Entity, _vehicle: Entity, how: i32) {
            self.log.push(format!("leave {how}"));
        }
        fn no_shuffle(&mut self, _ped: Entity, _on: bool) {}
        fn only_driver(&mut self, vehicle: Entity, ped: Option<Entity>) {
            match ped {
                Some(p) => self.only.insert(vehicle, p),
                None => self.only.remove(&vehicle),
            };
        }
        fn pressed(&mut self, action: u32) -> bool {
            self.buttons.contains(&action)
        }
        fn player_teleport(&mut self, pos: [f32; 3], heading: f32) {
            self.teleports += 1;
            if let Some(p) = self.player {
                self.coords.insert(p, pos);
                self.headings.insert(p, heading);
            }
            self.log.push(format!("teleport {pos:?} {heading}"));
        }
        fn no_wanted(&mut self, _player_ped: Entity) {
            self.no_wanted += 1;
        }
        fn allow_wanted(&mut self) {
            self.log.push("police".into());
        }
        fn raise_wanted(&mut self, _ped: Entity, stars: u8) {
            self.facts.stars = self.facts.stars.max(stars);
        }
        fn facts(&mut self, _player_ped: Entity) -> crate::deeds::Facts {
            self.facts
        }
        fn spots(&mut self) -> Vec<crate::atlas::Spot> {
            self.spots.clone()
        }
        fn machines(&mut self, _around: [f32; 3]) -> Vec<[f32; 3]> {
            self.machines.clone()
        }
        fn place_facts(&mut self, _name: u32, _at: [f32; 3]) -> crate::shops::PlaceFacts {
            Default::default()
        }
        fn held_weapon(&mut self, ped: Entity) -> Option<u32> {
            if Some(ped) == self.player { self.in_hand } else { self.copies_hold.get(&ped).copied() }
        }
        fn hold_weapon(&mut self, ped: Entity, weapon: u32) {
            self.log.push(format!("hold {ped:?} {weapon:x}"));
            self.copies_hold.insert(ped, weapon);
        }
        fn weapon_thing(&mut self, ped: Entity) -> Option<Entity> {
            if let Some(is) = self.things.get(&ped) {
                return Some(*is);
            }
            let weapon = *self.copies_hold.get(&ped)?;
            let e = [weapon as u64, 9];
            self.models.insert(e, weapon as u64);
            Some(e)
        }
        fn weapon_parts(&mut self, weapon: Entity) -> Option<Vec<u32>> {
            if let Some(made) = self.made.get(&weapon) {
                return Some(made.clone());
            }
            (weapon[1] == 9 || self.from_hand.contains(&weapon)).then(|| vec![self.models[&weapon] as u32, 7])
        }
        fn add_parts(&mut self, weapon: Entity, parts: &[u32]) -> bool {
            if let Some(made) = self.made.get_mut(&weapon).filter(|_| self.parts_go_on) {
                made.extend(parts);
            }
            self.parts.insert(weapon, parts.to_vec());
            self.parts_go_on
        }
        fn take_parts(&mut self, weapon: Entity, parts: &[u32]) -> bool {
            let made = self.made.get_mut(&weapon).filter(|_| self.parts_go_on);
            made.map(|m| m.retain(|p| !parts.contains(p))).is_some()
        }
        fn program(&mut self, _name: u32, _at: [f32; 3]) -> Option<crate::gunshop::Program> {
            self.program
        }
        fn start_program(&mut self, is: [u64; 2]) -> Option<i32> {
            self.log.push(format!("start program {is:?}"));
            self.program.as_mut()?.live = self.programs_start;
            Some(if self.programs_start { 5 } else { 3 })
        }
        fn open_hand(&mut self, ped: Entity) -> Option<Entity> {
            if self.hands_shut {
                return None;
            }
            let model = self.copies_hold.remove(&ped)? as u64;
            self.next_handle += 1;
            let e = [self.next_handle, 0];
            self.add_vehicle(e, model, [0.0; 3]);
            self.from_hand.insert(e);
            Some(e)
        }
        fn pose_object(&mut self, object: Entity, pos: [f32; 3], rot: [f32; 3]) {
            assert!(self.existing.contains(&object));
            self.coords.insert(object, pos);
            self.rotations.insert(object, rot);
        }
        fn take_weapon(&mut self, ped: Entity, weapon: u32) {
            self.log.push(format!("take {ped:?} {weapon:x}"));
            self.weapons.remove(&weapon);
        }
        fn is_weapon(&mut self, weapon: u32) -> bool {
            weapon != 0
        }
        fn aims(&mut self) -> bool {
            self.aiming
        }
        fn skeleton(&mut self, ped: Entity) -> Option<usize> {
            self.skeletons.get(&ped).copied()
        }
        fn nudge(&mut self, ped: Entity, to: [f32; 3]) -> bool {
            self.coords.insert(ped, to);
            true
        }
        fn has_weapon(&mut self, _ped: Entity, weapon: u32) -> bool {
            self.weapons.contains_key(&weapon)
        }
        fn give_weapon(&mut self, ped: Entity, weapon: u32, rounds: u32) {
            if Some(ped) != self.player {
                self.log.push(format!("give {ped:?} {weapon:x}"));
            }
            if !self.nothing_comes && !(rounds > 0 && self.take_no_round.contains(&weapon)) {
                self.weapons.insert(weapon, rounds as i32);
            }
        }
        fn rounds(&mut self, _ped: Entity, weapon: u32) -> Option<(i32, i32)> {
            self.weapons.get(&weapon).filter(|&&n| n > 0).map(|&n| (n, 100))
        }
        fn raise_rounds(&mut self, _ped: Entity, weapon: u32, to: i32) {
            if let Some(n) = self.weapons.get_mut(&weapon) {
                *n = to.max(*n);
            }
        }
        fn ammo_kind(&mut self, _ped: Entity, weapon: u32) -> Option<u32> {
            self.ammo.get(&weapon).copied()
        }
        fn belongings(&mut self) -> Option<crate::bag::Bag> {
            self.bag.clone()
        }
        fn set_stack(&mut self, item: u32, slot: u32, n: u32) -> bool {
            let Some(bag) = self.bag.as_mut().filter(|_| !self.nothing_comes) else { return false };
            bag.stacks.retain(|s| s.0 != item);
            if n > 0 {
                bag.stacks.push((item, slot, n as i64));
            }
            true
        }
        fn take_loot(&mut self, item: u32, n: i64) -> bool {
            let Some(bag) = self.bag.as_mut().filter(|_| !self.nothing_comes) else { return false };
            bag.loot.iter_mut().filter(|l| l.0 == item).for_each(|l| l.1 -= n);
            bag.loot.retain(|l| l.1 > 0);
            true
        }
        fn drop_sacks(&mut self) -> bool {
            self.bag.iter_mut().for_each(|b| b.sacks = 0);
            true
        }
        fn heal(&mut self, _ped: Entity, part: f32) {
            self.facts.health = self.facts.health.map(|h| (h + part).min(1.0));
        }
        fn far_height(&mut self, _x: f32, _y: f32) -> Option<f32> {
            self.far
        }
        fn ground(&mut self, from: [f32; 3]) -> Option<f32> {
            let on = self.counter.filter(|c| (c.0..=c.1).contains(&from[0])).map_or(0.0, |c| c.2);
            self.ground.map(|z| if z + on <= from[2] { z + on } else { z })
        }
        fn sees(&mut self, _from: [f32; 3], _to: [f32; 3]) -> Option<bool> {
            Some(!self.walled)
        }
        fn touch(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<Option<crate::natives::Touch>> {
            self.touches += 1;
            let mut first: Option<(f32, Entity)> = None;
            for (e, model) in self.models.iter().filter(|m| self.existing.contains(m.0) && self.placed.get(m.0) == Some(&true)) {
                let (Some(at), Some(turn)) = (self.coords.get(e), self.headings.get(e)) else { continue };
                let (sin, cos) = (-turn.to_radians()).sin_cos();
                let own = |p: [f32; 3]| {
                    let d: [f32; 3] = std::array::from_fn(|k| p[k] - at[k]);
                    [d[0] * cos - d[1] * sin, d[0] * sin + d[1] * cos, d[2]]
                };
                let (a, b) = (own(from), own(to));
                for boxed in self.built.get(model).into_iter().flatten() {
                    let (mut near, mut far) = (0.0f32, 1.0f32);
                    for k in 0..3 {
                        let way = if (b[k] - a[k]).abs() < 1e-6 { 1e-6 } else { b[k] - a[k] };
                        let [p, q] = [0, 1].map(|i| (boxed[i][k] - a[k]) / way);
                        (near, far) = (near.max(p.min(q)), far.min(p.max(q)));
                    }
                    if near > 0.0 && near <= far && first.is_none_or(|f| near < f.0) {
                        first = Some((near, *e));
                    }
                }
            }
            Some(first.map(|(t, entity)| crate::natives::Touch { at: std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t), entity }))
        }
        fn repair(&mut self, _vehicle: Entity) {
            self.facts.vehicle = self.facts.vehicle.map(|(v, _)| (v, 1.0));
        }
        fn shooting(&mut self, ped: Entity) -> bool {
            if self.player != Some(ped) {
                return self.copies_fire && self.fired.iter().any(|f| f.0 == ped);
            }
            self.shooting
        }
        fn is_gun(&mut self, weapon: u32) -> bool {
            !seventh_proto::fight::is_melee(weapon)
        }
        fn strikes(&mut self, _ped: Entity) -> bool {
            self.swings
        }
        fn health_of(&mut self, e: Entity) -> Option<(i32, i32)> {
            if self.new_health > 0 && self.player != Some(e) && self.existing.contains(&e) {
                self.health.entry(e).or_insert((self.new_health, self.new_health));
            }
            self.health.get(&e).copied()
        }
        fn set_health(&mut self, e: Entity, health: i32, _by: Option<Entity>) {
            let h = self.health.entry(e).or_insert((health, health));
            // As the game: the dead stay dead.
            if h.0 > 0 {
                h.0 = health.min(h.1);
            }
        }
        fn make_fair(&mut self, ped: Entity) {
            self.fair.insert(ped);
        }
        fn armour(&mut self, _ped: Entity) -> f32 {
            self.armour
        }
        fn hurt(&mut self, ped: Entity, damage: i32, by: Option<Entity>, weapon: u32) {
            self.log.push(format!("hurt {damage} {weapon:x}"));
            let worn = self.armour.min(damage as f32);
            self.armour -= worn;
            let taken = (damage - worn as i32 - self.spares).max(0);
            if let Some(h) = self.health.get_mut(&ped).filter(|h| h.0 > 0) {
                h.0 = (h.0 - taken).max(1);
            }
            self.harms.extend(by.map(|by| (ped, by)));
        }
        fn hurt_by(&mut self, e: Entity, by: Entity) -> bool {
            self.harms.contains(&(e, by))
        }
        fn forget_hurt(&mut self, e: Entity) {
            self.harms.retain(|h| h.0 != e);
        }
        fn shield(&mut self, _ped: Entity, on: bool) {
            self.shielded = on;
        }
        fn view(&mut self) -> Option<([f32; 3], [f32; 3])> {
            self.view
        }
        fn no_tracker(&mut self, _ped: Entity) {
            self.untracked += 1;
        }
        fn fire(&mut self, by: Entity, to: [f32; 3]) -> bool {
            self.fired.push((by, to));
            true
        }
        fn show_shot(&mut self, by: Entity, from: [f32; 3], to: [f32; 3], weapon: u32) {
            self.shots.push((by, from, to, weapon));
        }
        fn knock_down(&mut self, _ped: Entity, _ms: u32) {
            self.lies = true;
        }
        fn get_up(&mut self, _ped: Entity) {
            self.lies = false;
        }
        fn ways_of(&mut self, ped: Entity) -> Option<crate::natives::Ways> {
            Some(self.ways.get(&ped).copied().unwrap_or_default())
        }
        fn give_ways(&mut self, ped: Entity, ways: crate::natives::Ways, personality: Option<u32>) {
            // As the game: the player's own ped does not take one.
            if let Some(p) = personality.filter(|_| self.player != Some(ped)) {
                self.personalities.insert(ped, p);
            }
            self.ways.insert(ped, ways);
        }
        fn keep_personality(&mut self, ped: Entity, personality: u32) -> Option<bool> {
            Some(self.personalities.insert(ped, personality) != Some(personality))
        }
        fn aim_at(&mut self, ped: Entity, to: [f32; 3], at: [f32; 3], pace: f32) {
            self.aims.push((ped, to, at, pace));
        }
        fn no_phone(&mut self) {}
        fn hands_off(&mut self, _now: u64, on: bool) {
            self.hands_off = on;
        }
        fn no_solo(&mut self, _player_ped: Option<Entity>) {
            self.solo_off += 1;
        }

        fn manners_of(&mut self, _ped: Entity) -> (Option<Vec<u32>>, Option<Vec<u32>>) {
            self.manners.clone()
        }

        fn manner_now(&mut self, _ped: Entity) -> crate::manner::Now {
            self.manner
        }

        fn walk_loaded(&mut self, _ped: Entity, _walk: u32) -> bool {
            self.walks_loaded
        }

        fn set_walk(&mut self, _ped: Entity, walk: u32) {
            self.log.push(format!("walk {walk}"));
        }

        fn set_mood(&mut self, _ped: Entity, mood: u32) {
            self.log.push(format!("mood {mood}"));
        }

        fn gait(&mut self, _ped: Entity) -> Gait {
            self.gait
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.log.push(format!("request {model:#x}"));
            self.loaded_models.contains(&model)
        }
        fn is_dead(&mut self, e: Entity) -> bool {
            match self.health.get(&e) {
                Some(h) => h.0 <= 0 || self.dead && self.player == Some(e),
                None => self.dead,
            }
        }
        fn model_of(&mut self, e: Entity) -> Option<u64> {
            self.models.get(&e).copied()
        }
        fn model_valid(&mut self, model: u64) -> bool {
            model != 0 && !self.unknown_models.contains(&model)
        }
        fn load_model(&mut self, model: u64) -> bool {
            !self.unknown_models.contains(&model)
        }
        fn start_object(&mut self, model: u64, pos: [f32; 3]) -> Option<u32> {
            self.next_handle += 1;
            let e = [self.next_handle, 0];
            self.add_vehicle(e, model, pos);
            self.making.push((self.next_handle as u32, self.making_takes, e));
            Some(self.next_handle as u32)
        }
        fn place_object(&mut self, object: Entity, pos: [f32; 3], turn: f32, solid: bool) {
            self.coords.insert(object, pos);
            self.headings.insert(object, turn);
            self.placed.insert(object, solid);
            self.unseen.remove(&object);
        }
        fn show_object(&mut self, object: Entity, seen: bool) {
            if seen {
                self.unseen.remove(&object);
            } else {
                self.unseen.insert(object);
            }
        }
        fn delete_object(&mut self, object: Entity) {
            self.existing.remove(&object);
            self.deleted.push(object);
        }
        fn move_object(&mut self, object: Entity, pos: [f32; 3]) {
            assert!(self.existing.contains(&object));
            self.coords.insert(object, pos);
        }
        fn fade_object(&mut self, object: Entity, alpha: u8) {
            self.alphas.insert(object, alpha);
        }
        fn clock(&mut self) -> Option<(i32, i32)> {
            self.clock
        }
        fn set_clock(&mut self, hour: i32, minute: i32) {
            self.clock = Some((hour, minute));
        }
        fn set_day_second(&mut self, second: u32) {
            self.clock = Some((second as i32 / 3_600, second as i32 / 60 % 60));
        }
        fn set_weather(&mut self, weather: u32) {
            self.sky = (weather, weather, 0.0);
        }
        fn mix_weather(&mut self, from: u32, to: u32, part: f32) -> bool {
            if !self.no_mix {
                self.sky = (from, to, part);
            }
            !self.no_mix
        }
        fn weather(&mut self) -> Option<(u32, u32)> {
            Some((self.sky.0, self.sky.1))
        }
        fn show_players(&mut self, _now: u64, seen: &[crate::whereabouts::Seen]) {
            self.on_map = seen.to_vec();
        }
        fn hold_clock(&mut self, on: bool) {
            self.clock_held = on;
        }
        fn indoors(&mut self, on: bool) {
            self.indoors = on;
        }
        fn light(&mut self, pos: [f32; 3], _colour: [u8; 3], reach: f32, _power: f32) {
            self.lights.push((pos, reach));
        }
        fn poll_ped(&mut self, ticket: u32) -> PedTask {
            let Some(i) = self.making.iter().position(|m| m.0 == ticket) else { return PedTask::Refused };
            if self.making[i].1 > 0 {
                self.making[i].1 -= 1;
                return PedTask::Waiting;
            }
            PedTask::Done(self.making.remove(i).2)
        }
        fn change_player_ped(&mut self, ped: Entity) {
            // What the player has goes with the body.
            if self.player != Some(ped) {
                self.weapons.clear();
                self.bag = self.bag.take().map(|_| Default::default());
            }
            self.player = Some(ped);
        }
        fn show_body(&mut self, ped: Entity) {
            self.log.push(format!("show {ped:?}"));
        }
        fn hide_body(&mut self, ped: Entity, hide: bool) {
            self.hidden.push((ped, hide));
            put(&mut self.unseen_peds, ped, hide);
            put(&mut self.frozen, ped, hide);
        }
        fn spare(&mut self, ped: Entity, on: bool) {
            put(&mut self.spared, ped, on);
        }
        fn show(&mut self, ped: Entity, on: bool) {
            put(&mut self.unseen_peds, ped, !on);
        }
        fn keep_still(&mut self) {
            self.stills += 1;
        }
        fn set_waypoint(&mut self, at: [f32; 2]) {
            self.waypoint = Some(at);
        }
        fn clear_waypoint(&mut self) {
            self.waypoint = None;
        }
        fn keep_aboard(&mut self) {
            self.kept_aboard += 1;
        }
        fn checkpoint(&mut self, at: [f32; 3], finish: bool) -> Option<i32> {
            if self.no_checkpoints {
                return None;
            }
            self.next_handle += 1;
            self.checkpoints.insert(self.next_handle as i32, (at, finish));
            Some(self.next_handle as i32)
        }
        fn remove_checkpoint(&mut self, marker: i32) {
            self.checkpoints.remove(&marker);
        }
        fn waypoint(&mut self) -> Option<[f32; 2]> {
            self.waypoint
        }
        fn upright(&mut self, vehicle: Entity) {
            self.log.push(format!("upright {vehicle:?}"));
        }
        fn cast(&mut self, _now: u64, look: &Look, pos: [f32; 3], heading: f32) -> Cast {
            if !self.request_model(look.model) {
                return Cast::Wait;
            }
            match self.start_ped(look.model, As::Look(look.preset), pos, heading) {
                Some(ticket) => Cast::Made { ticket, whole: !self.faceless.contains(&look.model) },
                None => Cast::Refused,
            }
        }
        fn upkeep(&mut self, _now: u64) {}
        fn shape(&mut self, _now: u64, ped: Entity, figure: &[i8; seventh_proto::look::FIGURES]) {
            self.shapes.insert(ped, *figure);
        }
        fn make_look(&mut self, pieces: &[(u32, u32)]) -> Result<(u32, [u32; 3]), Vec<u32>> {
            let unknown: Vec<u32> = pieces.iter().map(|p| p.0).filter(|i| self.unknown_pieces.contains(i)).collect();
            if !unknown.is_empty() {
                return Err(unknown);
            }
            self.looks_made.push(pieces.to_vec());
            let n = self.looks_made.len() as u32;
            Ok((n, [n, 1, 3]))
        }
        fn release_look(&mut self, handle: u32) {
            self.looks_back.push(handle);
        }
        fn start_ped(&mut self, model: u64, look: As, pos: [f32; 3], heading: f32) -> Option<u32> {
            if self.refused_models.contains(&model) {
                return None;
            }
            self.next_handle += 1;
            let e = [self.next_handle, 2];
            self.existing.insert(e);
            self.coords.insert(e, pos);
            self.headings.insert(e, heading);
            self.created.push(e);
            self.models.insert(e, model);
            let body = ["bodyuppers", "bodylowers"].map(|c| Drawn { item: joaat("", c), category: joaat("", c), state: 0 });
            self.drawn.insert(e, self.people.get(&model).cloned().unwrap_or(body.to_vec()));
            self.made_as.push((model, look));
            self.log.push(format!("create {model:#x}"));
            let ticket = self.next_handle as u32;
            self.making.push((ticket, self.making_takes, e));
            Some(ticket)
        }
        fn make_guard(&mut self, ped: Entity, _accuracy: i32) {
            self.fair.insert(ped);
        }
        fn attack(&mut self, ped: Entity, whom: Entity) {
            self.attacks.push((ped, whom));
        }
        fn make_passive(&mut self, ped: Entity) {
            self.log.push(format!("passive {ped:?}"));
            self.fair.remove(&ped);
        }
        fn make_real(&mut self, ped: Entity, seated: bool, drives: Option<(Entity, f32)>) {
            self.log.push(format!("real {ped:?} {seated} {:?}", drives.map(|d| d.0)));
        }
        fn delete_ped(&mut self, ped: Entity) {
            self.existing.remove(&ped);
            self.deleted.push(ped);
        }
        fn drawn(&mut self, ped: Entity) -> Option<Vec<Drawn>> {
            self.drawn.get(&ped).cloned()
        }
        fn put_on(&mut self, ped: Entity, item: u32, state: u32) -> bool {
            let Some(&category) = self.wearable.get(&item) else { return false };
            if !self.never_lands.contains(&item) {
                let on = self.drawn.entry(ped).or_default();
                on.retain(|d| d.item != item);
                on.push(Drawn { item, category, state });
            }
            true
        }
        fn take_off(&mut self, ped: Entity, categories: &[u32], clothes: bool) -> bool {
            let on = self.drawn.entry(ped).or_default();
            if clothes && !crate::clothes::has_body(on) {
                return false;
            }
            on.retain(|d| !categories.contains(&d.category));
            true
        }
        fn take_piece_off(&mut self, ped: Entity, item: u32) {
            self.drawn.entry(ped).or_default().retain(|d| d.item != item);
        }
        fn build_look(&mut self, ped: Entity) -> bool {
            self.builds += 1;
            let drops = &self.build_drops;
            self.drawn.entry(ped).or_default().retain(|d| !drops.contains(&d.item));
            true
        }
        fn looks_of(&mut self, _ped: Entity) -> Vec<u32> {
            vec![self.preset, 0x88]
        }
        fn look_of(&mut self, _ped: Entity) -> Option<u32> {
            Some(self.preset)
        }
        fn colours_of(&mut self, item: u32) -> Vec<u32> {
            vec![item, item + 1]
        }
        fn hud(&mut self, on: bool) {
            self.hud = on;
        }
        fn film(&mut self, shot: Option<Shot>) {
            self.shot = shot;
        }
        fn menu(&mut self, feed: Option<Feed>) -> Wish {
            self.fed = feed;
            self.wish.clone()
        }
        fn running_scripts(&mut self) -> Vec<(u32, u32)> {
            self.scripts.clone()
        }
        fn hash_of_thread(&mut self, thread: u32) -> u32 {
            self.scripts.iter().find(|s| s.0 == thread).map_or(0, |s| s.1)
        }
        fn request_exit(&mut self, thread: u32) {
            self.exits.push(thread);
        }
        fn refuse_scripts(&mut self, on: bool) {
            self.gate = on;
        }
        fn hold_pause(&mut self, on: bool) {
            self.pause_held = on;
        }
        fn map_available(&mut self) -> bool {
            true
        }
        fn map_open(&mut self) -> bool {
            self.map_up
        }
        fn map_key(&mut self, _ready: bool, _open: bool) -> bool {
            std::mem::take(&mut self.map_wish)
        }
        fn launch_map(&mut self) -> bool {
            self.maps_opened += 1;
            self.map_up = true;
            true
        }
        fn map_upkeep(&mut self, _now: u64) {
            self.upkeeps += 1;
        }
        fn world_gone(&mut self) {}
        fn script_cams_off(&mut self) {
            self.cams_off += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeGame;
    use super::*;

    const FALLBACK: u64 = 0xF00D;
    const BOB: u64 = 0xB0B;

    fn info(net: u16, model: Option<u64>, x: f32) -> RemoteInfo {
        let look = model.map(|model| Look { model, ..Look::default() });
        RemoteInfo { net, look, manner: Manner::default(), pose: Some(Pose { pos: [x, 0.0, 0.0], ..Pose::default() }), seat: None, way: None, dead: false, npc: None, fresh: true }
    }

    #[test]
    fn one_creation_per_frame_after_the_model_loads() {
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB]);
        let mut peds = RemotePeds::new(FALLBACK);
        let remotes = [info(1, Some(BOB), 1.0), info(2, None, 2.0), info(3, Some(BOB), 3.0)];
        peds.update(&mut g, 1000, &remotes);
        assert_eq!(g.created.len(), 1, "one per frame");
        assert_eq!(peds.len(), 0, "the game takes at least a frame to make it");
        peds.update(&mut g, 1016, &remotes);
        assert_eq!(peds.len(), 1);
        peds.update(&mut g, 1032, &remotes);
        assert_eq!(g.created.len(), 3);
        assert_eq!(peds.get(1).unwrap().model, BOB);
        assert_eq!(peds.get(2).unwrap().model, FALLBACK, "no appearance: the fallback");
        // Where it belongs, it is left alone; far off it is put there.
        g.set_coords = 0;
        peds.update(&mut g, 1048, &remotes);
        assert_eq!(g.set_coords, 0);
        g.coords.insert(peds.get(1).unwrap().ped.unwrap(), [50.0, 0.0, 0.0]);
        peds.update(&mut g, 1064, &remotes);
        assert_eq!(g.set_coords, 1);
        assert!(g.log.iter().any(|l| l.starts_with("passive")));
    }

    #[test]
    fn a_copy_that_sits_is_held_where_its_player_is_until_they_get_up() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(BOB);
        let mut peds = RemotePeds::new(FALLBACK);
        let i = info(1, Some(BOB), 1.0);
        (0..5).for_each(|t| peds.update(&mut g, 1_000 + t * 16, &[i]));
        let ped = peds.get(1).unwrap().ped.unwrap();
        // Its own ground is near enough for one who walks, not for one who sits.
        g.coords.insert(ped, [1.0, 0.0, 0.2]);
        peds.resting.insert(1);
        peds.update(&mut g, 1_100, &[i]);
        assert!(g.frozen.contains(&ped) && g.coords[&ped] == [1.0, 0.0, 0.0]);
        let mut dead = i;
        dead.dead = true;
        peds.update(&mut g, 1_116, &[dead]);
        assert!(g.frozen.is_empty(), "it falls as the dead do");
        (0..20).for_each(|t| peds.update(&mut g, 1_132 + t * 16, &[i]));
        let ped = peds.get(1).unwrap().ped.unwrap();
        assert!(g.frozen.contains(&ped));
        peds.resting.clear();
        peds.update(&mut g, 1_500, &[i]);
        assert!(g.frozen.is_empty());
    }

    #[test]
    fn a_copy_without_bones_aims_as_told_and_lowers_the_weapon_again() {
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB]);
        let mut peds = RemotePeds::new(FALLBACK);
        let mut now = 1_000;
        let mut run = |g: &mut FakeGame, peds: &mut RemotePeds, ms: u64, i: RemoteInfo| {
            for _ in 0..ms / 16 {
                now += 16;
                peds.update(g, now, &[i]);
            }
            now
        };
        let i = info(1, Some(BOB), 1.0);
        run(&mut g, &mut peds, 100, i);
        let ped = peds.get(1).unwrap().ped.unwrap();
        assert!(g.personalities.contains_key(&ped), "it aims and fights as a player does");
        assert!(g.aims.is_empty());
        // Ahead of the player, on the spot, and not again every frame.
        peds.aiming.insert(1);
        run(&mut g, &mut peds, 1_000, i);
        assert_eq!(g.aims, [(ped, [1.0, 0.0, 0.0], [1.0, AIM_M, AIM_UP_M], 0.0)]);
        // On the way, and where they shot.
        let mut walks = i;
        walks.pose = i.pose.map(|p| Pose { vel: [2.0, 0.0, 0.0], ..p });
        let t = run(&mut g, &mut peds, 32, walks);
        peds.shot(1, t, [9.0, 9.0, 1.0]);
        run(&mut g, &mut peds, 400, walks);
        assert_eq!(*g.aims.last().unwrap(), (ped, [2.5, 0.0, 0.0], [9.0, 9.0, 1.0], 1.0));
        // Their bones do it better; and no more once they stop.
        let n = g.aims.len();
        peds.posed.insert(1);
        run(&mut g, &mut peds, 3_000, i);
        peds.posed.clear();
        peds.aiming.clear();
        run(&mut g, &mut peds, 3_000, i);
        assert_eq!(g.aims.len(), n);
        assert!(peds.get(1).unwrap().aims.is_none());
    }

    #[test]
    fn a_model_that_never_loads_or_is_refused_falls_back() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        let mut peds = RemotePeds::new(FALLBACK);
        let remotes = [info(1, Some(BOB), 1.0)];
        peds.update(&mut g, 0, &remotes);
        assert!(g.created.is_empty(), "the model is not loaded yet");
        peds.update(&mut g, 5_000, &remotes);
        assert!(g.created.is_empty());
        peds.update(&mut g, 25_001, &remotes);
        assert_eq!(peds.bad_models(), &[BOB], "given up after 25 s");
        peds.update(&mut g, 25_017, &remotes);
        assert_eq!(g.created.len(), 1);
        assert_eq!(peds.get(1).unwrap().model, FALLBACK);

        // Refused outright: the fallback on the next frame; a refused fallback retries in 3 s.
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB]);
        g.refused_models.extend([BOB, FALLBACK]);
        let mut peds = RemotePeds::new(FALLBACK);
        peds.update(&mut g, 0, &remotes);
        assert_eq!(peds.bad_models(), &[BOB]);
        peds.update(&mut g, 16, &remotes);
        assert_eq!(peds.get(1).unwrap().fails, 2);
        assert_eq!(peds.get(1).unwrap().next_try, 16 + 3000);
        peds.update(&mut g, 1000, &remotes);
        assert_eq!(peds.get(1).unwrap().fails, 2, "not before 3 s");
        g.refused_models.clear();
        peds.update(&mut g, 3016, &remotes);
        assert_eq!(g.created.len(), 1);
    }

    #[test]
    fn deleted_by_the_game_is_recreated_and_gone_or_stale_is_removed() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        let mut peds = RemotePeds::new(FALLBACK);
        let mut remotes = vec![info(1, None, 1.0), info(2, None, 2.0)];
        for t in [0, 8, 16] {
            peds.update(&mut g, t, &remotes);
        }
        assert_eq!(peds.len(), 2);
        let e1 = peds.get(1).unwrap().ped.unwrap();
        // The game removed it.
        g.existing.remove(&e1);
        peds.update(&mut g, 32, &remotes);
        assert_eq!(peds.get(1).unwrap().ped, None);
        assert_eq!(peds.recreated, 1);
        peds.update(&mut g, 500, &remotes);
        assert_eq!(peds.get(1).unwrap().ped, None, "a second's pause first");
        peds.update(&mut g, 1100, &remotes);
        peds.update(&mut g, 1116, &remotes);
        assert!(peds.get(1).unwrap().ped.is_some());
        assert_eq!(g.created.len(), 3);
        // Stale: no pose for 5 s.
        remotes[1].fresh = false;
        peds.update(&mut g, 1200, &remotes);
        assert_eq!(peds.get(2).unwrap().ped, None);
        assert_eq!(g.deleted.len(), 1);
        remotes[1].fresh = true;
        peds.update(&mut g, 1216, &remotes);
        peds.update(&mut g, 1232, &remotes);
        assert!(peds.get(2).unwrap().ped.is_some(), "back with the next pose");
        // Gone from the list.
        remotes.remove(0);
        peds.update(&mut g, 1300, &remotes);
        assert!(peds.get(1).is_none());
        assert_eq!(g.deleted.len(), 2);
        peds.clear(&mut g);
        assert!(peds.is_empty());
        assert_eq!(g.deleted.len(), 3);
    }

    #[test]
    fn another_look_is_put_on_and_another_person_is_another_ped() {
        use seventh_proto::look::{HAT, Worn};
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB, 6]);
        g.wearable.insert(20, crate::clothes::joaat("", "hats"));
        let mut peds = RemotePeds::new(FALLBACK);
        let mut remotes = [info(1, Some(BOB), 1.0)];
        let mut now = 0;
        let mut run = |g: &mut FakeGame, peds: &mut RemotePeds, remotes: &[RemoteInfo]| {
            for _ in 0..60 {
                now += 16;
                peds.update(g, now, remotes);
            }
        };
        run(&mut g, &mut peds, &remotes);
        remotes[0].look.as_mut().unwrap().wear(HAT, Some(Worn { item: 20, variant: 0 }));
        run(&mut g, &mut peds, &remotes);
        assert_eq!(g.created.len(), 1);
        assert!(g.drawn[&g.created[0]].iter().any(|d| d.item == 20));
        remotes[0].look = Some(Look { model: 6, ..Look::default() });
        run(&mut g, &mut peds, &remotes);
        assert_eq!((g.created.len(), g.deleted.len()), (2, 1));
        assert_eq!(peds.get(1).unwrap().model, 6);
    }

    #[test]
    fn someone_of_the_street_is_made_as_theirs_and_lies_where_they_died() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(0x55);
        let mut peds = RemotePeds::new(0);
        let mut r = [RemoteInfo { npc: Some(Model { model: 0x55, look: 9 }), ..info(1, None, 1.0) }];
        for t in 0..3 {
            peds.update(&mut g, t * 16, &r);
        }
        let ped = peds.get(1).unwrap().ped.unwrap();
        assert_eq!(g.models[&ped], 0x55);
        r[0].dead = true;
        peds.update(&mut g, 64, &r);
        peds.update(&mut g, 80, &r);
        assert_eq!(g.log.iter().filter(|l| **l == format!("kill {ped:?}")).count(), 1);
        // A player gets up again as a new ped.
        r[0].dead = false;
        peds.update(&mut g, 96, &r);
        assert!(g.deleted.contains(&ped));
    }

    #[test]
    fn a_player_walks_sits_and_gets_out() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        let car = [77, 0];
        g.add_vehicle(car, 5, [1.0, 0.0, 0.0]);
        let mut peds = RemotePeds::new(FALLBACK);
        let mut r = [info(1, None, 1.0)];
        for t in 0..3 {
            peds.update(&mut g, t * 16, &r);
        }
        let ped = peds.get(1).unwrap().ped.unwrap();
        r[0].pose.as_mut().unwrap().vel = [1.5, 0.0, 0.0];
        peds.update(&mut g, 64, &r);
        assert!(g.log.last().is_some_and(|l| l.starts_with("go")), "{:?}", g.log.last());
        // In a vehicle that is not here yet, then is.
        r[0].seat = Some(Seat { car: None, seat: 0 });
        peds.update(&mut g, 80, &r);
        peds.update(&mut g, 96, &r);
        assert_eq!(g.hidden, [(ped, true)]);
        r[0].seat = Some(Seat { car: Some(car), seat: 0 });
        peds.update(&mut g, 112, &r);
        assert_eq!((g.hidden.last(), g.seated.get(&ped)), (Some(&(ped, false)), Some(&(car, 0))));
        // Fallen off: back in the seat a moment later.
        g.seated.clear();
        peds.update(&mut g, 128, &r);
        assert!(g.seated.is_empty());
        peds.update(&mut g, 1200, &r);
        assert_eq!(g.seated.get(&ped), Some(&(car, 0)));
        // Its player begins to get out: so does it, and it is not put back.
        r[0].way = Some(Way { into: None, out: true, at: 1210 });
        peds.update(&mut g, 1210, &r);
        assert!(g.log.contains(&format!("get out {ped:?}")));
        g.seated.clear();
        peds.update(&mut g, 2400, &r);
        assert!(g.seated.is_empty());
        r[0].seat = None;
        peds.update(&mut g, 2416, &r);
        // And in again by the door, seated a moment after its player at the latest.
        r[0].way = Some(Way { into: Some((car, -1)), out: false, at: 2432 });
        peds.update(&mut g, 2432, &r);
        assert_eq!(g.log.last().unwrap(), &format!("get in {ped:?} {car:?} -1"));
        let n = g.log.len();
        peds.update(&mut g, 2448, &r);
        assert_eq!(g.log.len(), n, "it does not walk meanwhile");
        r[0].seat = Some(Seat { car: Some(car), seat: -1 });
        peds.update(&mut g, 3400, &r);
        assert!(g.seated.is_empty());
        peds.update(&mut g, 5500, &r);
        assert_eq!(g.seated.get(&ped), Some(&(car, -1)));
    }

    #[test]
    fn a_copy_whose_bones_are_its_players_is_where_they_are_without_a_jump() {
        let pose = |x: f32, z: f32, flags: u8| Pose { pos: [x, 0.0, z], flags, ..Pose::default() };
        assert_eq!(beside([0.0; 3], &pose(0.1, 0.1, 0)), Some([0.1, 0.0, 0.0]), "on this game's ground");
        assert_eq!(beside([0.0; 3], &pose(0.1, 0.1, F_FALL)), Some([0.1, 0.0, 0.1]));
        assert_eq!(beside([0.0; 3], &pose(0.001, 0.1, 0)), None);
        let (mut at, mut most, mut frames) = ([0.0f32; 3], 0.0f32, 0);
        while let Some(to) = beside(at, &pose(3.0, 0.0, 0)) {
            (most, frames, at) = (most.max(to[0] - at[0]), frames + 1, to);
        }
        assert!(most < 0.8 && frames < 12, "{most} {frames}");
    }

    #[test]
    fn a_copy_out_of_a_vehicle_goes_on_foot_in_the_end() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        let car = [77, 0];
        g.add_vehicle(car, 5, [1.0, 0.0, 0.0]);
        let mut peds = RemotePeds::new(FALLBACK);
        let mut r = [info(1, None, 1.0)];
        r[0].seat = Some(Seat { car: Some(car), seat: 0 });
        for t in 0..4 {
            peds.update(&mut g, t * 16, &r);
        }
        let ped = peds.get(1).unwrap().ped.unwrap();
        assert_eq!(g.seated.get(&ped), Some(&(car, 0)));
        // Out by itself, or in the end by us.
        r[0].seat = None;
        peds.update(&mut g, 1216, &r);
        assert!(g.log.contains(&format!("get out {ped:?}")));
        g.set_coords = 0;
        peds.update(&mut g, 1232, &r);
        assert_eq!(g.set_coords, 0);
        peds.update(&mut g, 3300, &r);
        assert_eq!(g.set_coords, 1);
    }

    #[test]
    fn a_player_who_leaves_while_their_ped_is_made_leaves_none_behind() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        g.making_takes = 5;
        let mut peds = RemotePeds::new(FALLBACK);
        peds.update(&mut g, 0, &[info(1, None, 1.0)]);
        assert_eq!(g.created.len(), 1);
        peds.update(&mut g, 16, &[]);
        for _ in 0..3 {
            peds.sweep(&mut g, 0);
        }
        assert!(g.deleted.is_empty(), "not there yet");
        for _ in 0..4 {
            peds.sweep(&mut g, 0);
        }
        assert_eq!(g.deleted, g.created);
    }
}
