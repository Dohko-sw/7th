//! Fights between players. Blows and falls are seen by the bones ([`crate::pose`]); this is what
//! bones do not tell: that a blow or a shot met someone, what it did to them, and the shots.
//!
//! Who strikes decides, on what they see: their game hurts the copy of the other as anybody of its
//! own, and the health the copy loses is the hit ([`copies`]). It is told at once, the copy has its
//! health back, and the game of the one struck does it to their own body, with the game's own
//! reaction ([`own`]); everybody sees that by their bones and their HEALTH node. The server checks
//! each hit (`online/server/src/fights.rs`). A shot is told besides, and fired again from the
//! copy's hand without damage ([`shots`]).
//!
//! The way of it, and what was tried in the game: FasterMP's `mods/sixm/src/{combat,world}.rs` and
//! VI:MP's `client/{combat.h,combatsync.h}`, both GPL-3.0-or-later. See CREDITS.md.
//!
//! Every line in the log begins with "online: fight:".

use seventh_proto::fight::{Kind, UNARMED, is_melee};
use seventh_proto::{ENTITY_PED, ENTITY_PLAYER, EVENT_SHOOT};

use crate::natives::{Entity, Game};
use crate::net::{Act, Outgoing, Shared, Told};
use crate::remotes::RemotePeds;

mod copies;
mod own;
mod shots;

pub use own::Vital;

/// What came longer ago than this is over: a loading, the character menu.
const HIT_OLD_MS: u64 = 3_000;
const SHOT_OLD_MS: u64 = 1_000;
/// Nothing waits longer than this for its movement.
const LAG_MOST_MS: u32 = 250;

/// Whether the `n`th of a kind is written in the log: the first ones, then fewer and fewer.
fn often(n: u32) -> bool {
    n <= 8 || n.is_power_of_two()
}

#[derive(Debug, Default)]
pub struct Fight {
    session: u32,
    acts: copies::Acts,
    copies: copies::Copies,
    /// The guards other games make, whom the player may fight ([`crate::homes`]).
    posts: copies::Copies,
    pub foes: std::collections::BTreeSet<u16>,
    /// What the others did to those this game makes, for who looks after them.
    pub on_ours: Vec<seventh_proto::fight::Hit>,
    own: own::Own,
    shots: shots::Shots,
    /// What came and is not shown yet: when, and what.
    late: Vec<(u64, Told)>,
    /// Nothing hurts the player ([`crate::powers`]).
    pub spared: bool,
}

impl Fight {
    /// Before the weapon in hand is told: whether it has to be told now, for a shot or a blow of
    /// it follows.
    pub fn look(&mut self, g: &mut impl Game, now: u64, ped: Entity, dead: bool) -> bool {
        self.acts.look(g, now, ped, dead)
    }

    /// One frame, after the copies were placed.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &mut impl Game, now: u64, net: &Shared, ped: Entity, dead: bool, peds: &mut RemotePeds, passers: &mut RemotePeds, out: &mut Vec<Outgoing>) {
        if net.session != self.session {
            self.clear(g);
            self.session = net.session;
        }
        let shot = self.acts.fired(now);
        if let Some(to) = shot {
            out.push(Outgoing::Event { event: EVENT_SHOOT, data: seventh_proto::shot(to) });
        }
        self.copies.step(g, now, net, ped, &self.acts, &|_, kind| kind == ENTITY_PLAYER, peds, out);
        let foes = std::mem::take(&mut self.foes);
        self.posts.step(g, now, net, ped, &self.acts, &|id, kind| kind == ENTITY_PED && foes.contains(&id), passers, out);

        let copy = |id: u16| peds.get(id).filter(|p| p.stands()).and_then(|p| p.ped);
        let there: Vec<Entity> = net.remotes.values().filter(|r| r.kind == ENTITY_PLAYER).filter_map(|r| copy(r.net)).collect();
        self.own.step(g, now, ped, dead, &there);
        let told = std::mem::take(&mut *net.fights.lock().unwrap_or_else(|e| e.into_inner()));
        // A copy shows its player's movements a little later than they come: the bullet leaves and
        // the blow lands with them, not before.
        let fresh = told.into_iter().filter(|t| now.saturating_sub(t.at) <= if matches!(t.what, Act::Hit(_)) { HIT_OLD_MS } else { SHOT_OLD_MS });
        self.late.extend(fresh.map(|t| (now + peds.lags.get(&t.from).map_or(0, |&ms| ms.min(LAG_MOST_MS) as u64), t)));
        let due: Vec<Told> = self.late.extract_if(.., |l| l.0 <= now).map(|l| l.1).collect();
        for Told { from, what, .. } in due {
            let copy = |id: u16| peds.get(id).or_else(|| passers.get(id)).filter(|p| p.stands()).and_then(|p| p.ped);
            let Some(who) = net.remotes.get(&from) else { continue };
            match what {
                Act::Hit(hit) if net.my_id.is_some_and(|me| me != hit.victim) => self.on_ours.push(hit),
                Act::Hit(_) if self.spared => {}
                Act::Hit(hit) => self.own.take(g, now, ped, (&who.name, copy(from)), &hit),
                Act::Shot(to) => {
                    let weapon = net.weapons.get(&from).map(|w| w.0);
                    if let (Some(by), Some(weapon), false) = (copy(from), weapon, who.dead) {
                        self.shots.show(g, now, ped, (&who.name, by, who.seat.is_some()), to, weapon);
                        if peds.get(from).is_some() { &mut *peds } else { &mut *passers }.shot(from, now, to);
                    }
                }
            }
        }
        let quiet = shot.is_none() && !self.acts.lately(now);
        self.shots.step(g, now, ped, quiet);
    }

    /// Nobody is here any more (leaving, a loading screen): what was done to the player's own body
    /// is undone; the copies are gone.
    pub fn clear(&mut self, g: &mut impl Game) {
        self.own.clear(g);
        self.shots.clear(g);
        (self.acts, self.copies, self.late) = Default::default();
        (self.posts, self.foes, self.on_ours) = Default::default();
    }
}

#[cfg(test)]
mod tests;
