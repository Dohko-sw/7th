//! Trailers: the one behind the truck the player drives is shared as one of their vehicles, its
//! pose sent with the truck's, and the truck says which it is (`NODE_TOW`). The others place both
//! by their poses, each going through the other, so that nothing of their game pulls at them.
//! Whoever takes the wheel of a truck that pulls one asks for the trailer too, and hooks it on in
//! their own game. One that came loose is hooked on again by backing up to it.
//!
//! Rules and times from VI:MP's `client/tow.h` and `client/towsync.h`, GPL-3.0-or-later.

use std::collections::{BTreeMap, BTreeSet};

use seventh_house::haul::{trailer, TRAILERS};
use seventh_proto::NODE_TOW;

use crate::cars::{Cars, DRIVER, View};
use crate::natives::{Entity, Game};
use crate::net::Outgoing;

const LOOK_MS: u64 = 200;
/// Two that go through each other are told so again.
const THROUGH_MS: u64 = 500;
/// Without a trailer for so long: it came loose, and it is not a hiccup of one frame.
const OFF_MS: u64 = 500;
const ASK_MS: u64 = 1_000;
const HOOK_MS: u64 = 700;
/// The trailer of a truck taken over is hooked on within this, or stays where it is.
const GIVE_UP_MS: u64 = 12_000;
/// How far the game looks for the hitch: of a trailer that hung there, and when backing up.
pub(crate) const HOOK_M: f32 = 10.0;
const BACK_M: f32 = 2.5;
/// Backing up faster than this, this long after it came loose, with a trailer this near.
const BACK_MPS: f32 = 0.2;
const LOOSE_MS: u64 = 4_000;
const BEHIND_M: f32 = 18.0;

/// The truck the player is at the wheel of.
#[derive(Debug, Clone, Copy)]
struct Wheel {
    truck: u16,
    since: u64,
    /// It pulled one here since then: what it says follows the game from now on.
    pulled: bool,
    off: Option<u64>,
    asked: Option<u64>,
    hooked: Option<u64>,
    loose: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Tow {
    at: u64,
    wheel: Option<Wheel>,
    /// What each truck was last said to pull, mine too.
    said: BTreeMap<u16, u16>,
    /// The pairs of the others that go through each other here.
    through: BTreeSet<(Entity, Entity)>,
    through_at: u64,
}

fn due(at: Option<u64>, every: u64, now: u64) -> bool {
    at.is_none_or(|t| now.saturating_sub(t) >= every)
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

impl Tow {
    /// The world went, or the server did.
    pub(crate) fn clear(&mut self) {
        *self = Tow::default();
    }

    /// From now on this truck of the player's says it pulls that trailer, or none.
    pub(crate) fn say(&mut self, truck: u16, trailer: u16, out: &mut Vec<Outgoing>) {
        if self.said.get(&truck).copied().unwrap_or(0) != trailer {
            tracing::info!("online: truck {truck} pulls trailer {trailer}");
            if trailer == 0 {
                self.said.remove(&truck);
            } else {
                self.said.insert(truck, trailer);
            }
            out.push(Outgoing::NodeOf { net: truck, node: NODE_TOW, data: trailer.to_le_bytes().to_vec() });
        }
    }

    /// Each frame, before the vehicles are sent.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, cars: &mut Cars, view: &View, out: &mut Vec<Outgoing>) {
        if now.saturating_sub(self.at) < LOOK_MS {
            return;
        }
        self.at = now;
        for c in &view.cars {
            match view.tows.get(&c.net) {
                Some(&t) => self.said.insert(c.net, t),
                None => self.said.remove(&c.net),
            };
        }
        self.said.retain(|truck, _| view.owned.contains(truck) || view.tows.contains_key(truck));
        self.mine(g, now, ped, cars, view, out);
        self.theirs(g, now, cars);
    }

    fn mine(&mut self, g: &mut impl Game, now: u64, ped: Entity, cars: &mut Cars, view: &View, out: &mut Vec<Outgoing>) {
        cars.tows = None;
        let at_wheel = g.vehicle_of(ped).filter(|&t| g.in_seat(t, DRIVER.into()) == Some(ped));
        let Some((car, truck)) = at_wheel.filter(|&t| cars.is_mine(t)).and_then(|t| Some((t, cars.net_of(t)?))) else {
            self.wheel = None;
            return;
        };
        let w = match &mut self.wheel {
            Some(w) if w.truck == truck => w,
            w => w.insert(Wheel { truck, since: now, pulled: false, off: None, asked: None, hooked: None, loose: 0 }),
        };
        if let Some(trailer) = g.trailer_of(car) {
            (w.pulled, w.off) = (true, None);
            let net = cars.net_of(trailer);
            if cars.is_mine(trailer) {
                cars.tows = Some(trailer);
                if let Some(net) = net {
                    self.say(truck, net, out);
                }
                return;
            }
            // Someone pulls it, or sits in it.
            let others = net.is_some_and(|n| view.driven.contains(&n) || view.tows.iter().any(|(t, pulled)| *pulled == n && view.driven.contains(t)));
            if others {
                g.unhitch(car);
                w.loose = now;
            } else if due(w.asked, ASK_MS, now) {
                w.asked = Some(now);
                match net {
                    Some(net) => cars.take_over(net, out),
                    None => cars.own(g, now, trailer, out),
                }
            }
            return;
        }
        if let Some(&trailer) = self.said.get(&truck) {
            if !w.pulled && now.saturating_sub(w.since) < GIVE_UP_MS {
                // It hung behind for whoever drove before: the same one, on it again.
                let Some(behind) = cars.handle(trailer) else { return };
                if !cars.is_mine(behind) {
                    if due(w.asked, ASK_MS, now) {
                        w.asked = Some(now);
                        cars.take_over(trailer, out);
                    }
                } else if due(w.hooked, HOOK_MS, now) {
                    w.hooked = Some(now);
                    g.hitch(car, behind, HOOK_M);
                }
                return;
            }
            if now.saturating_sub(*w.off.get_or_insert(now)) >= OFF_MS {
                w.loose = now;
                self.say(truck, 0, out);
            }
            return;
        }
        // Backing up to one that stands there.
        let (Some(at), Some(rot), Some(v)) = (g.coords(car), g.rotation(car), g.velocity(car)) else { return };
        let (sin, cos) = rot[2].sin_cos();
        if now.saturating_sub(w.loose) < LOOSE_MS || v[1] * cos - v[0] * sin > -BACK_MPS {
            return;
        }
        let pulled: BTreeSet<u16> = self.said.values().copied().collect();
        let behind = |g: &mut _, e: Entity| {
            let p = Game::coords(g, e).filter(|p| (p[1] - at[1]) * cos - (p[0] - at[0]) * sin < 0.0)?;
            Some((far(p, at), e)).filter(|d| d.0 <= BEHIND_M)
        };
        let of_ours = |g: &mut _, e: Entity| Game::model_of(g, e).is_some_and(|m| (0..TRAILERS.len()).any(|n| trailer(n) == m));
        let near = cars.all().into_iter().filter(|(net, e)| !net.is_some_and(|n| pulled.contains(&n)) && of_ours(g, *e));
        let near: Vec<Entity> = near.map(|c| c.1).collect();
        if let Some((_, e)) = near.into_iter().filter_map(|e| behind(g, e)).min_by(|a, b| a.0.total_cmp(&b.0)) {
            g.hitch(car, e, BACK_M);
        }
    }

    /// The others' trucks and what they pull: two that are only placed, and nothing between them.
    fn theirs(&mut self, g: &mut impl Game, now: u64, cars: &Cars) {
        let pairs = self.said.iter().filter_map(|(&truck, &trailer)| Some((cars.handle(truck)?, cars.handle(trailer)?)));
        let pairs: BTreeSet<(Entity, Entity)> = pairs.filter(|p| !cars.is_mine(p.0)).collect();
        for &(a, b) in self.through.difference(&pairs) {
            if g.entity_exists(a) && g.entity_exists(b) {
                g.pass_through(a, b, false);
            }
        }
        let again = now.saturating_sub(self.through_at) >= THROUGH_MS;
        if again {
            self.through_at = now;
        }
        for &(truck, trailer) in &pairs {
            if again || !self.through.contains(&(truck, trailer)) {
                g.pass_through(truck, trailer, true);
            }
            if g.trailer_of(truck).is_some() {
                g.unhitch(truck);
            }
        }
        self.through = pairs;
    }
}

#[cfg(test)]
mod tests;
