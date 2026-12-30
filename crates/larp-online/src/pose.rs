//! Every movement of a player, on their copy in the others' games: the bones their game drew are
//! sent some 22 times a second ([`look`]) and written into the copy's, before the game works out
//! muscles and clothes from them ([`title`]), on one clock with the body's place ([`play`]). So a
//! gesture, an aim, a fall or the way into a car shows without anybody naming it. The copy's own
//! tasks go on underneath: they are what is seen without poses, and again once these stop.
//!
//! The method is FasterMP's (`mods/sixm`, GPL-3.0-or-later). See CREDITS.md.
//!
//! Every line in the log begins with "online: pose:".

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use seventh_proto::pose::{Bones, Rig};

use crate::natives::{Entity, Game};
use crate::net::Shared;
use crate::remotes::{RemoteInfo, RemotePeds};
use crate::tick::PEOPLE_DELAY_MS;

pub mod look;
pub mod play;
pub mod title;

use look::Looker;
use play::Play;
use title::{BOARD, Board, Drawn, Frame, Known, SLOTS, hooked, known};

static OFF: AtomicBool = AtomicBool::new(false);

/// `/anim`: the others' poses shown or not, for this player. What it is now.
pub(crate) fn switch() -> bool {
    let on = OFF.fetch_xor(true, Ordering::Relaxed);
    tracing::info!("online: pose: {} by the player", if on { "on" } else { "off" });
    on
}

/// Whose skeleton it is is looked at again this often: another may come at the same address.
const RIG_EVERY_MS: u64 = 1_000;
const YIELD_MS: f32 = 150.0;
/// To the game's reaction to a blow, which lasts about that.
const REACT_MS: f32 = 40.0;
const TELL_EVERY_MS: u64 = 60_000;
/// Welcomed this long and the server said nothing of poses: it does not know them.
const ANSWER_MS: u64 = 15_000;

/// A body's skeleton as last looked at.
#[derive(Debug, Clone, Copy)]
struct Seen {
    skeleton: usize,
    rig: Rig,
    known: &'static Known,
    at: u64,
}

#[derive(Debug)]
struct Shown {
    play: Play,
    slot: Option<usize>,
    /// The copy the next is of.
    ped: Option<Entity>,
    seen: Option<Seen>,
    /// How far the bones give way to the copy's own way in or out of a vehicle, 0 to 1; when last.
    yields: f32,
    at: u64,
    /// Said in the log: the first pose shown, another rig.
    told: bool,
    differs: bool,
}

#[derive(Debug, Default)]
struct Told {
    server: Option<bool>,
    sent: bool,
    broken: bool,
}

/// Since the last line in the log.
#[derive(Debug, Default)]
struct Counts {
    /// Frames in which poses of someone could not be shown, by why ([`WHY`]).
    not: [u32; WHY.len()],
    since: u64,
    sent: u32,
    taken: u32,
    dry: u32,
    behind: u32,
}

const WHY: [&str; 6] =
    ["no copy", "no skeleton", "one whose bones are not built", "one that cannot be read", "one kind too many", "no room"];

pub struct Poses {
    board: &'static Board,
    /// Whether the game calls us.
    live: fn() -> bool,
    looker: Looker,
    own: Option<Seen>,
    shown: BTreeMap<u16, Shown>,
    drawn: Drawn,
    frame: Box<Frame>,
    session: u32,
    welcomed: u64,
    told: Told,
    counts: Counts,
}

impl Default for Poses {
    fn default() -> Poses {
        Poses::on(&BOARD, hooked)
    }
}

/// Looks whose skeleton it is, when it is another or was not looked at for a while. One seen before
/// whose bones the game has not built now (nobody looks at it) is still the same.
fn look_at(seen: &mut Option<Seen>, drawn: &mut Drawn, now: u64, skeleton: usize) -> Option<Seen> {
    if seen.is_none_or(|s| s.skeleton != skeleton || now.saturating_sub(s.at) >= RIG_EVERY_MS) {
        if drawn.read(skeleton) {
            let rig = drawn.rig();
            *seen = known(rig).map(|known| Seen { skeleton, rig, known, at: now });
        } else if let Some(s) = seen.as_mut().filter(|s| s.skeleton == skeleton && drawn.got == 0) {
            s.at = now;
        } else {
            *seen = None;
        }
    }
    *seen
}

impl Poses {
    fn on(board: &'static Board, live: fn() -> bool) -> Poses {
        Poses {
            board,
            live,
            looker: Looker::default(),
            own: None,
            shown: BTreeMap::new(),
            drawn: Drawn::default(),
            frame: Box::new(Frame::EMPTY),
            session: 0,
            welcomed: 0,
            told: Told::default(),
            counts: Counts::default(),
        }
    }

    fn works(&mut self) -> bool {
        if self.board.broken() {
            if !std::mem::replace(&mut self.told.broken, true) {
                tracing::warn!("online: pose: the game's bones could not be read where they were expected: off until it is started again");
                self.clear();
            }
            return false;
        }
        (self.live)()
    }

    /// Nobody is shown any more (leaving, a loading screen).
    pub fn clear(&mut self) {
        (0..SLOTS).for_each(|i| self.board.hide(i));
        self.board.learn_from(0, None);
        (self.own, self.shown) = Default::default();
        self.looker.forget();
    }

    /// The player's own bones, if they are to be sent now. `nearest`: the nearest other player.
    pub fn own(&mut self, g: &mut impl Game, now: u64, net: &Shared, ped: Entity, dead: bool, nearest: Option<f32>) -> Option<Bones> {
        if net.session != self.session {
            self.clear();
            (self.session, self.welcomed, self.told.server) = (net.session, now, None);
        }
        if !self.works() {
            return None;
        }
        if self.told.server != Some(net.relays_bones) && (net.relays_bones || now.saturating_sub(self.welcomed) >= ANSWER_MS) {
            self.told.server = Some(net.relays_bones);
            tracing::info!("online: pose: the server {}", if net.relays_bones { "passes them on" } else { "knows none: none are sent" });
        }
        let Some(skeleton) = g.skeleton(ped) else {
            if self.own.take().is_some() {
                self.board.learn_from(0, None);
            }
            return None;
        };
        let was = self.own.map(|s| (s.skeleton, s.rig));
        let seen = look_at(&mut self.own, &mut self.drawn, now, skeleton);
        if seen.map(|s| (s.skeleton, s.rig)) != was {
            self.board.learn_from(skeleton, seen.map(|s| s.known));
            self.looker.forget();
        }
        // Who died falls in each game by itself.
        let seen = seen.filter(|s| s.known.ready() && !dead && net.relays_bones)?;
        if !self.looker.due(now, nearest?) || !self.drawn.read(skeleton) || self.drawn.rig() != seen.rig {
            return None;
        }
        let b = self.looker.look(now, &self.drawn, |i| seen.known.animated(i))?;
        self.counts.sent += 1;
        if !std::mem::replace(&mut self.told.sent, true) {
            tracing::info!(
                "online: pose: first one sent: {} bones of {} (rig {:08x}), {} places, {} bytes",
                b.turns.len(),
                b.rig.shared,
                b.rig.print,
                b.places.len(),
                b.encode().len()
            );
        }
        Some(b)
    }

    /// Takes what came, and has each player with poses followed on their clock: body and bones.
    pub fn clock(&mut self, now: u64, net: &Shared, infos: &mut [RemoteInfo]) {
        let came = std::mem::take(&mut *net.bones.lock().unwrap_or_else(|e| e.into_inner()));
        if !self.works() || OFF.load(Ordering::Relaxed) {
            self.shown.clear();
            return;
        }
        for (id, clock, bones) in came {
            if let Some(info) = infos.iter().find(|i| i.net == id && !i.dead) {
                let s = self.shown.entry(info.net).or_insert_with(|| Shown {
                    play: Play::new(PEOPLE_DELAY_MS as f64),
                    slot: None,
                    ped: None,
                    seen: None,
                    yields: 0.0,
                    at: now,
                    told: false,
                    differs: false,
                });
                s.play.take(now, clock, bones);
            }
        }
        let Some(clock) = net.server_now(now) else { return };
        self.shown.retain(|id, s| {
            let Some(info) = infos.iter_mut().find(|i| i.net == *id && !i.dead) else { return false };
            let ready = s.seen.is_some_and(|k| k.rig == s.play.rig && k.known.ready());
            let goes_on = s.play.advance(now, clock, ready, PEOPLE_DELAY_MS as f64);
            if goes_on && let Some(r) = net.remotes.get(id) {
                info.pose = r.timeline.at(clock.wrapping_sub(s.play.behind())).or(info.pose);
            }
            self.counts.taken += std::mem::take(&mut s.play.taken);
            self.counts.dry += std::mem::take(&mut s.play.ran_dry);
            self.counts.behind = self.counts.behind.max(s.play.behind());
            // One whose rig differs stays, for the log says it once.
            goes_on || s.differs || s.told
        });
    }

    /// Whether the copy of this player shows their bones: it is then exactly where they are.
    pub fn moves(&self, id: u16) -> bool {
        self.shown.get(&id).is_some_and(|s| s.slot.is_some() && s.play.weight * (1.0 - s.yields) > 0.5)
    }

    /// How long until the copy of this player shows what they did just now, in ms.
    pub fn lag(&self, id: u16, clock: u32) -> u32 {
        self.shown.get(&id).filter(|_| self.moves(id)).map_or(0, |s| s.play.lag(clock))
    }

    /// Hands the bones of this frame to the game's threads.
    pub fn show(&mut self, g: &mut impl Game, now: u64, net: &Shared, peds: &RemotePeds) {
        self.tell(now);
        let mut used = [false; SLOTS];
        if let Some(clock) = net.server_now(now).filter(|_| self.works()) {
            for (id, s) in &mut self.shown {
                let was = s.slot.take();
                let ped = peds.get(*id);
                let copy = ped.and_then(|p| p.ped);
                if s.ped != copy {
                    (s.ped, s.seen) = (copy, None);
                }
                let Some(skeleton) = copy.and_then(|e| g.skeleton(e)) else {
                    self.counts.not[copy.is_some() as usize] += 1;
                    s.seen = None;
                    continue;
                };
                let over = if ped.is_some_and(|p| p.reacts(now)) { REACT_MS } else { YIELD_MS };
                let step = now.saturating_sub(std::mem::replace(&mut s.at, now)) as f32 / over;
                let step = if ped.is_some_and(|p| p.takes_bones(now)) { -step } else { step };
                s.yields = (s.yields + step).clamp(0.0, 1.0);
                let Some(seen) = look_at(&mut s.seen, &mut self.drawn, now, skeleton) else {
                    self.counts.not[if self.drawn.got == 0 { 2 } else if self.drawn.got < 0 { 3 } else { 4 }] += 1;
                    continue;
                };
                if s.play.rig.shared == 0 {
                    continue;
                }
                if seen.rig != s.play.rig {
                    if !std::mem::replace(&mut s.differs, true) {
                        tracing::warn!(
                            "online: pose: player {id}'s skeleton is another here ({} bones {:08x}, theirs {} {:08x}): walked as before",
                            seen.rig.shared,
                            seen.rig.print,
                            s.play.rig.shared,
                            s.play.rig.print
                        );
                    }
                    continue;
                }
                let free = |i: &usize| !used[*i] && !self.board.taken(*i, skeleton);
                let Some(slot) = was.filter(|&i| !used[i]).or_else(|| (0..SLOTS).find(free)) else {
                    self.counts.not[5] += 1;
                    continue;
                };
                (used[slot], s.slot) = (true, Some(slot));
                s.play.frame(clock, &mut self.frame);
                self.frame.weight *= 1.0 - s.yields;
                self.board.show(slot, skeleton, seen.known, &mut self.frame);
                if self.frame.weight > 0.0 && !std::mem::replace(&mut s.told, true) {
                    tracing::info!(
                        "online: pose: first one of player {id} shown: {} bones, {} ms behind the clock",
                        self.frame.turns,
                        s.play.behind()
                    );
                }
            }
        }
        (0..SLOTS).filter(|&i| !used[i]).for_each(|i| self.board.hide(i));
    }

    fn tell(&mut self, now: u64) {
        let c = &self.counts;
        if c.since == 0 {
            self.counts.since = now;
            return;
        }
        let ms = now.saturating_sub(c.since);
        if ms < TELL_EVERY_MS {
            return;
        }
        let written = self.board.written.swap(0, Ordering::Relaxed);
        if c.sent + c.taken > 0 {
            let a_second = |n: u32| n as f64 * 1_000.0 / ms as f64;
            tracing::info!(
                "online: pose: last minute: {:.1} sent a second, {:.1} received, {} players shown, at most {} ms behind, ran dry {} times, \
                 written {:.0} times a second",
                a_second(c.sent),
                a_second(c.taken),
                self.shown.values().filter(|s| s.slot.is_some()).count(),
                c.behind,
                c.dry,
                a_second(written)
            );
            let not: Vec<_> = WHY.iter().zip(c.not).filter(|w| w.1 > 0).map(|(why, n)| format!("{why} in {n} frames")).collect();
            if !not.is_empty() {
                tracing::info!("online: pose: last minute, not shown: {}", not.join(", "));
            }
        }
        self.counts = Counts { since: now, ..Counts::default() };
    }
}

#[cfg(test)]
mod tests;
