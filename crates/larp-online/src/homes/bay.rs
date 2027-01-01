//! The garage of a flat, which is an interior ([`seventh_house::block`]): one drives in, gets out
//! among one's vehicles, and drives out again. Each game makes its own copy of what stands there
//! ([`seventh_house::talk::Push::Bay`]); none of them is shared, and none moves. To take one out the
//! player sits at its wheel and accelerates: the picture goes dark, they are sent to the way out,
//! and the vehicle is made there with them in it, as any that leaves a garage ([`super::garage`]).

use std::collections::{BTreeMap, BTreeSet};

use seventh_house::block::{bay_of, places};
use seventh_house::talk::{self, As, Fetched, Go, Home, Pick, Stand, VOID};

use super::calls::{Calls, For};
use super::garage::{has_keys, site_of, AT_ONCE};
use super::page::Desk;
use super::stands::{Body, LOCKED, UNLOCKED};
use super::{near, tell, xyz, Homes, Step};
use crate::natives::{Entity, Game};

pub(super) const ACCELERATE: u32 = crate::clothes::joaat("input_", "veh_accelerate");
/// What stands there is hidden in the dark until then, and no longer than that.
const SET_MS: u64 = 12_000;
const LEAVE_EVERY_MS: u64 = 700;
const LEAVES_MS: u64 = 5_000;
/// The server answers, then sends the player out, and the streets come around them.
const ASKED_MS: u64 = 25_000;
const ARRIVES_MS: u64 = 40_000;
const AT_EXIT_M: f32 = 12.0;
/// Somebody is in the way: this long, then further along.
const WAITS_MS: u64 = 3_000;
const FURTHER_M: [f32; 3] = [0.0, 6.5, 13.0];
const SPEED: f32 = 4.0;
/// Never dark for longer, whatever goes wrong.
const DARK_MS: u64 = 45_000;
/// Nobody says it is still dark: it is not.
pub(super) const UNSAID_MS: u64 = 12_000;

/// How a vehicle leaves.
#[derive(Debug, Default)]
enum Out {
    #[default]
    No,
    /// The player leaves the copy first: it goes with the garage.
    Leaving { id: i64, car: Entity, since: u64, next: u64 },
    Asked { since: u64 },
    /// The server let it out: made once the player is there.
    Ready { f: Box<Fetched>, exit: [f32; 4], since: u64, there: Option<u64> },
    /// [`super::garage::Garage`] makes it.
    Made,
}

#[derive(Debug, Default)]
pub(super) struct Bay {
    /// Of which home, what stands there and how many more there is no place for.
    told: Option<(i64, Vec<Stand>, usize)>,
    /// The one the player came in, until they sit in it.
    aboard: Option<i64>,
    bodies: BTreeMap<i64, Body>,
    /// Those of the place one left, to be deleted once nobody sits in them.
    gone: Vec<(Entity, u64)>,
    orphans: Vec<u32>,
    /// Since when the player is in there, and whether all stood by then.
    since: Option<u64>,
    set: bool,
    hint: bool,
    /// The one just put away in the street: nobody's to share any more.
    entering: Option<Entity>,
    out: Out,
    dark: f32,
    dark_since: Option<u64>,
}

impl Bay {
    pub fn cars(&self) -> BTreeSet<Entity> {
        let here = self.bodies.values().filter_map(Body::car);
        here.chain(self.gone.iter().map(|g| g.0)).chain(self.entering).collect()
    }

    #[cfg(test)]
    pub fn car(&self, id: i64) -> Option<Entity> {
        self.bodies.get(&id)?.car()
    }

    /// Another interior, or the same one again: what stood in the last one goes.
    pub fn begin(&mut self, now: u64) {
        for (_, b) in std::mem::take(&mut self.bodies) {
            let (car, ticket) = b.parts();
            self.gone.extend(car.map(|c| (c, now)));
            self.orphans.extend(ticket);
        }
        (self.told, self.aboard, self.since, self.set) = (None, None, None, false);
    }

    pub fn told(&mut self, home: i64, cars: Vec<Stand>, aboard: Option<i64>, waiting: usize) {
        // Said again after it was driven in: once in it, one may get out.
        if self.told.is_none() {
            self.aboard = aboard;
        }
        self.told = Some((home, cars, waiting));
    }

    /// The vehicle the player brings in, still around them.
    pub fn comes(&mut self, car: Entity) {
        self.entering = Some(car);
    }

    /// The player is nowhere any more, or the connection went.
    pub fn clear(&mut self, now: u64) {
        self.begin(now);
        (self.out, self.entering, self.dark, self.dark_since) = (Out::No, None, 0.0, None);
    }

    /// The world went with all of them.
    pub fn world_gone(&mut self) {
        *self = Bay::default();
    }

    pub fn refused(&mut self) {
        self.out = Out::No;
    }

    /// It is out as far as the server goes; `exit`: where.
    pub fn fetched(&mut self, f: Fetched, exit: Option<[f32; 4]>, now: u64) {
        let Some(exit) = exit else { return self.refused() };
        self.out = Out::Ready { f: Box::new(f), exit, since: now, there: None };
    }

    /// Those nobody needs any more.
    fn sweep(&mut self, g: &mut impl Game, now: u64, ped: Entity) {
        self.orphans.retain(|&t| match g.poll_ped(t) {
            crate::engine::PedTask::Waiting => true,
            crate::engine::PedTask::Refused => false,
            crate::engine::PedTask::Done(e) => {
                g.delete_vehicle(e);
                false
            }
        });
        let riding = g.vehicle_of(ped);
        self.gone.retain(|&(car, since)| {
            if riding == Some(car) && now.saturating_sub(since) < LEAVES_MS {
                g.leave(ped, car, AT_ONCE);
                return true;
            }
            g.hide_vehicle(car, true);
            g.delete_vehicle(car);
            false
        });
        if self.entering.is_some_and(|c| !g.entity_exists(c)) {
            self.entering = None;
        }
    }

    /// What stands there, made once the floor does.
    fn stand(&mut self, g: &mut impl Game, now: u64, bay: u8, mine: bool) {
        let Some((_, cars, _)) = &self.told else { return };
        let away: Vec<i64> = self.bodies.keys().copied().filter(|id| !cars.iter().any(|c| c.car == *id)).collect();
        for id in away {
            let Some((car, ticket)) = self.bodies.remove(&id).map(Body::parts) else { continue };
            self.gone.extend(car.map(|c| (c, now)));
            self.orphans.extend(ticket);
        }
        for s in cars {
            let Some([x, y, turn]) = places(bay).get(usize::from(s.spot)).copied() else { continue };
            if self.bodies.contains_key(&s.car) || !g.request_model(s.model) {
                continue;
            }
            let at = [VOID[0] + x as f32 / 100.0, VOID[1] + y as f32 / 100.0, VOID[2], (turn as f32).to_radians()];
            self.bodies.insert(s.car, Body::make(g, now, s, at, if mine { UNLOCKED } else { LOCKED }));
        }
        let mut failed = Vec::new();
        for (id, b) in &mut self.bodies {
            if !b.step(g, now) {
                failed.push(*id);
            }
        }
        for id in failed {
            tracing::warn!("online: homes: vehicle {id} of the garage was not made");
            self.orphans.extend(self.bodies.remove(&id).and_then(|b| b.parts().1));
        }
    }

    fn settled(&self, now: u64) -> bool {
        self.told.as_ref().is_some_and(|(_, cars, _)| cars.iter().all(|c| self.bodies.get(&c.car).is_some_and(|b| b.is_settled(now))))
    }

    /// Towards the dark or out of it; what the desk is to show.
    fn curtain(&mut self, now: u64, seconds: f32, wanted: bool) -> f32 {
        if !wanted {
            self.dark_since = None;
        }
        let since = wanted.then(|| *self.dark_since.get_or_insert(now));
        let to = if since.is_some_and(|s| now.saturating_sub(s) < DARK_MS) { 1.0 } else { 0.0 };
        let step = (seconds * SPEED).min(1.0);
        self.dark += (to - self.dark).clamp(-step, step);
        self.dark
    }
}

/// Where on the way out it can be made now: a little further when someone stays in the way.
fn free(g: &mut impl Game, exit: [f32; 4], waited: u64) -> Option<[f32; 4]> {
    let (sin, cos) = exit[3].sin_cos();
    let along = |m: f32| [exit[0] - sin * m, exit[1] + cos * m, exit[2], exit[3]];
    let tries = if waited < WAITS_MS { 1 } else { FURTHER_M.len() };
    FURTHER_M[..tries].iter().map(|m| along(*m)).find(|at| !super::garage::taken(g, *at))
}

impl Homes {
    /// The garage the player is in, and whether its vehicles are theirs to take.
    fn in_bay(&self) -> Option<(u8, bool)> {
        let s = self.stay.as_ref()?;
        let n = bay_of(s.shell)?;
        Some((n, matches!(s.as_, As::Owner | As::Guest) && self.home(s.home).is_some_and(has_keys)))
    }

    /// The other interior of the flat the player is in: whether that is its garage, and what the
    /// key says.
    pub(super) fn through(&self) -> Option<(Go, &'static str)> {
        let s = self.stay.as_ref().filter(|s| matches!(s.as_, As::Owner | As::Guest))?;
        let h: &Home = self.home(s.home).filter(|h| h.bay != 0)?;
        let garage = bay_of(s.shell).is_none();
        Some((Go { home: h.id, garage }, if garage { "Descendre au garage" } else { "Monter à l'appart" }))
    }

    /// One frame of it, wherever the player is.
    pub(super) fn bay_frame(&mut self, g: &mut impl Game, now: u64, ped: Entity, seconds: f32, online: bool, d: &mut Desk) {
        self.bay.sweep(g, now, ped);
        let arrived = matches!(self.step, Step::Settling { .. } | Step::In);
        let bay = self.in_bay().filter(|_| arrived);
        if let Some((n, mine)) = bay {
            self.bay.stand(g, now, n, mine);
            self.sits(g, now, ped, d);
        }
        if std::mem::take(&mut self.bay.hint) {
            d.busy = None;
        }
        if let Some((_, true)) = bay.filter(|_| self.step == Step::In && online) {
            self.at_wheel(g, now, ped, d);
        }
        self.goes_out(g, now, ped, d);
        let wanted = self.is_dark(now);
        d.dark = (self.bay.curtain(now, seconds, wanted), now + UNSAID_MS);
    }

    fn is_dark(&self, now: u64) -> bool {
        let moves = matches!(self.step, Step::Coming { .. } | Step::Entering { .. } | Step::Settling { .. });
        let in_bay = self.in_bay().is_some();
        // Seen only once all of them stand there, and the player sits in the one they drove in.
        let sets = self.step == Step::In && in_bay && !self.bay.set && self.bay.since.is_none_or(|s| now.saturating_sub(s) < SET_MS);
        self.bay.entering.is_some() || !matches!(self.bay.out, Out::No) || moves && (self.within || in_bay) || sets
    }

    /// Puts who drove in back at the wheel, once.
    fn sits(&mut self, g: &mut impl Game, now: u64, ped: Entity, d: &mut Desk) {
        if self.step != Step::In {
            return;
        }
        let since = *self.bay.since.get_or_insert(now);
        if !self.bay.set {
            d.busy = Some("Ton garage s'ouvre…".into());
        }
        if let Some(car) = self.bay.aboard.and_then(|id| self.bay.bodies.get(&id)).filter(|b| b.is_settled(now)).and_then(Body::car) {
            self.bay.aboard = None;
            g.put_in_seat(ped, car, crate::cars::DRIVER.into());
        }
        if !self.bay.set && (self.bay.settled(now) && self.bay.aboard.is_none() || now.saturating_sub(since) >= SET_MS) {
            self.bay.set = true;
            d.busy = None;
            if let Some((_, _, more @ 1..)) = self.bay.told {
                let (s, have) = if more > 1 { ("s", "ont") } else { ("", "a") };
                tell(&format!("{more} véhicule{s} n'{have} pas de place ici : sors-en un, ou prends un garage plus grand."));
            }
        }
    }

    /// At the wheel of one of them: accelerating takes it out.
    fn at_wheel(&mut self, g: &mut impl Game, now: u64, ped: Entity, d: &mut Desk) {
        if !self.bay.set || !matches!(self.bay.out, Out::No) {
            return;
        }
        let Some(car) = g.vehicle_of(ped).filter(|c| g.in_seat(*c, crate::cars::DRIVER.into()) == Some(ped)) else { return };
        let Some(id) = self.bay.bodies.iter().find(|b| b.1.car() == Some(car)).map(|b| *b.0) else { return };
        if g.pressed(ACCELERATE) {
            self.bay.out = Out::Leaving { id, car, since: now, next: now };
            return;
        }
        (d.busy, self.bay.hint) = (Some("Accélère pour sortir du garage".into()), true);
    }

    fn goes_out(&mut self, g: &mut impl Game, now: u64, ped: Entity, d: &mut Desk) {
        self.bay.out = match std::mem::take(&mut self.bay.out) {
            Out::No => return,
            Out::Leaving { id, car, since, mut next } => {
                if g.vehicle_of(ped).is_none() {
                    let Some(home) = self.stay.as_ref().map(|s| s.home) else { return };
                    self.calls.ask(talk::GARAGE_OUT, &Pick { home, car: id }, For::Driven { home }, now);
                    Out::Asked { since: now }
                } else if now.saturating_sub(since) >= LEAVES_MS {
                    tell("Réessaie dans un instant.");
                    Out::No
                } else {
                    if now >= next {
                        next = now + LEAVE_EVERY_MS;
                        g.leave(ped, car, AT_ONCE);
                    }
                    Out::Leaving { id, car, since, next }
                }
            }
            Out::Asked { since } if now.saturating_sub(since) < ASKED_MS => Out::Asked { since },
            Out::Asked { .. } => Out::No,
            Out::Ready { f, exit, since, there } => {
                d.busy = Some("Ton véhicule arrive…".into());
                let here = self.step == Step::Out && g.coords(ped).is_some_and(|p| near(p, xyz(exit)) < AT_EXIT_M);
                let arrived = there.or(here.then_some(now));
                let at = arrived.and_then(|t| free(g, exit, now.saturating_sub(t)));
                if let Some(at) = at.filter(|_| self.garage.idle()) {
                    self.garage.comes_out(at);
                    self.garage.make(*f, now);
                    Out::Made
                } else if now.saturating_sub(since) >= ARRIVES_MS || arrived.is_some_and(|t| now.saturating_sub(t) >= 4 * WAITS_MS) {
                    d.busy = None;
                    tell("La sortie du garage est bouchée : ton véhicule y est resté.");
                    Out::No
                } else {
                    Out::Ready { f, exit, since, there: arrived }
                }
            }
            Out::Made if self.garage.makes() => Out::Made,
            Out::Made => Out::No,
        };
    }

    /// The server's answer to a vehicle that leaves.
    pub(super) fn driven_out(&mut self, now: u64, home: i64, f: Option<Fetched>) {
        let exit = self.home(home).and_then(site_of).map(|s| s.1);
        match f {
            Some(f) => self.bay.fetched(f, exit, now),
            None => self.bay.refused(),
        }
    }
}

/// On foot at the garage's point, or from one interior to the other.
pub(super) fn go(calls: &mut Calls, to: Go, now: u64) {
    let then = For::Went;
    if !calls.waits(&then) {
        calls.ask(talk::GARAGE_GO, &to, then, now);
    }
}
