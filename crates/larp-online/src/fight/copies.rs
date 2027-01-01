//! The copies as bodies the player can strike, and what the player's blows and shots did to them.
//!
//! A ped made by a script is a friend of the player's for the game: its aim and its blows pass it
//! by. In the group of strangers FasterMP puts it in they lock on and land, seen in the game
//! (`make_fightable`, 2026-12-07); its other reactions stay blocked, so that it never fights by
//! itself. Only the player hurts it (VI:MP's `tame`): the others' shots shown here do not.
//!
//! The game says by itself who hurt whom, but misses many blows and shots (VI:MP's `combat.h`):
//! what the player just did, and where, says it as well.

use std::collections::{BTreeMap, VecDeque};

use seventh_proto::fight::{EVENT_HIT, Hit};

use super::*;
use crate::remotes::apart;

/// A ped made this instant is not written to (FasterMP's `health_baseline.rs`: it broke the game).
const SETTLE_MS: u64 = 100;
/// Farther than this a copy is left alone: the game keeps less of those far away, and asking for
/// what it does not keep takes it down (VI:MP).
const FAIR_M: f32 = 150.0;
const UNFAIR_M: f32 = 180.0;
/// Less than this a copy loses by itself.
const LEAST: i32 = 2;
/// What came of a shot of ours this long ago, whose line passes this near a copy's middle.
const SHOT_MS: u64 = 1_000;
const SHOT_NEAR_M: f32 = 3.0;
const SHOT_FAR_M: f32 = 300.0;
/// What came of a blow this long ago, this near.
const BLOW_MS: u64 = 1_000;
const BLOW_M: f32 = 2.5;
/// A blow takes its health in some frames; the next of a combo is 540 ms later (FasterMP).
const SAME_BLOW_MS: u64 = 200;
/// A blow that wounds or knocks out takes no amount: the game sets the health to a level. It is
/// told as a hard one.
const HARD: i32 = 30;
const KNOCKED_OUT: i32 = 10;
/// The game keeps a mark on who was wounded, who then takes no orders: another copy, once the
/// fight is over.
const CALM_MS: u64 = 4_000;
/// How far along its line a shot is said to go.
const AIM_M: f32 = 60.0;

type V3 = [f32; 3];

#[derive(Debug, Clone, Copy)]
struct Fired {
    at: u64,
    from: V3,
    to: V3,
    weapon: u32,
}

impl Fired {
    fn passes(&self, by: V3) -> bool {
        let len = apart(self.from, self.to);
        if len < 0.01 {
            return false;
        }
        let way: V3 = std::array::from_fn(|k| (self.to[k] - self.from[k]) / len);
        let along: f32 = (0..3).map(|k| (by[k] - self.from[k]) * way[k]).sum();
        let nearest: V3 = std::array::from_fn(|k| self.from[k] + way[k] * along);
        (-SHOT_NEAR_M..=SHOT_FAR_M).contains(&along) && apart(nearest, by) <= SHOT_NEAR_M
    }
}

/// What the player did lately that can hurt someone.
#[derive(Debug, Default)]
pub(super) struct Acts {
    shots: VecDeque<Fired>,
    swung: Option<u64>,
    /// What it swung, if not the hands: a gun's butt counts as them.
    swings: Option<u32>,
    on_foot: bool,
}

impl Acts {
    pub(super) fn look(&mut self, g: &mut impl Game, now: u64, ped: Entity, dead: bool) -> bool {
        if dead {
            *self = Acts::default();
            return false;
        }
        self.shots.retain(|s| now.saturating_sub(s.at) <= SHOT_MS);
        self.on_foot = !g.gait(ped).in_vehicle;
        let (mut did, before) = (false, self.swung);
        if self.on_foot && g.strikes(ped) {
            self.swings = g.held_weapon(ped).filter(|&w| is_melee(w));
            self.swung = Some(now);
            did = before.is_none_or(|b| now.saturating_sub(b) > BLOW_MS);
        }
        if g.shooting(ped)
            && let Some(weapon) = g.held_weapon(ped).filter(|&w| g.is_gun(w))
            && let (Some((eye, turn)), Some(from)) = (g.view(), g.coords(ped))
        {
            // Ahead is along y, as for the bodies.
            let ahead = [-turn[2].sin() * turn[0].cos(), turn[2].cos() * turn[0].cos(), turn[0].sin()];
            let to: V3 = std::array::from_fn(|k| eye[k] + ahead[k] * AIM_M);
            if to.iter().all(|v| v.is_finite()) {
                self.shots.push_back(Fired { at: now, from, to, weapon });
                did = true;
            }
        }
        did
    }

    /// The shot of this frame: where it went.
    pub(super) fn fired(&self, now: u64) -> Option<V3> {
        self.shots.back().filter(|s| s.at == now).map(|s| s.to)
    }

    pub(super) fn lately(&self, now: u64) -> bool {
        !self.shots.is_empty() || self.swung.is_some_and(|at| now.saturating_sub(at) <= BLOW_MS)
    }

    /// Which of them hurt someone who is at `it`, if any did.
    fn did(&self, now: u64, me: V3, it: V3, named: bool) -> Option<(Kind, u32)> {
        let swung = self.swung.filter(|at| now.saturating_sub(*at) <= BLOW_MS);
        let blow = (self.on_foot && apart(me, it) <= BLOW_M && (swung.is_some() || named)).then_some((Kind::Blow, self.swings.unwrap_or(UNARMED)));
        let shot = self.shots.iter().rev().find(|s| s.passes(it));
        match (shot, blow) {
            // Both: the later one.
            (Some(s), Some(b)) if swung.is_some_and(|at| at > s.at) => Some(b),
            (Some(s), _) => Some((Kind::Shot, s.weapon)),
            (None, b) => b,
        }
    }
}

/// One player's copy, as it was last left.
#[derive(Debug, Clone, Copy)]
struct Body {
    ped: Entity,
    passives: u32,
    since: u64,
    /// The health it has when nobody touches it; `None`: it cannot be hurt.
    full: Option<i32>,
    struck: Option<u64>,
    wounded: Option<u64>,
}

#[derive(Debug, Default)]
pub(super) struct Copies {
    bodies: BTreeMap<u16, Body>,
    said: bool,
    hits: u32,
    others: u32,
}

impl Copies {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn step(&mut self, g: &mut impl Game, now: u64, net: &Shared, me: Entity, acts: &Acts, whom: &dyn Fn(u16, u8) -> bool, peds: &mut RemotePeds, out: &mut Vec<Outgoing>) {
        let Some(at) = g.coords(me) else { return };
        self.bodies.retain(|id, _| net.remotes.get(id).is_some_and(|r| whom(*id, r.kind)));
        let heist = crate::heist::on(net).map(|t| &*t.0);
        let races = crate::race::on(net).is_some();
        let mates: Vec<u16> = net.party.iter().filter_map(|p| p.group.as_ref()).flat_map(|g| &g.members).map(|m| m.net).collect();
        for (&id, r) in net.remotes.iter().filter(|(id, r)| whom(**id, r.kind)) {
            let copy = peds.get(id).filter(|p| p.stands() && !r.dead).and_then(|p| Some((p.ped?, p.passives)));
            let Some((ped, passives)) = copy.filter(|c| c.0 != me) else {
                self.bodies.remove(&id);
                continue;
            };
            let fresh = Body { ped, passives, since: now, full: None, struck: None, wounded: None };
            let b = self.bodies.entry(id).or_insert(fresh);
            if (b.ped, b.passives) != (ped, passives) {
                *b = fresh;
            }
            let Some(it) = g.coords(ped) else { continue };
            let far = apart(at, it);
            // The game's own rule for a friend: aim and blows pass them by.
            // In a heist the teams are what counts, not the group; in a race nobody is hurt.
            if races || heist.map_or_else(|| mates.contains(&id), |p| crate::heist::is_mate(p, id)) {
                if b.full.is_some() {
                    g.make_passive(ped);
                    *b = fresh;
                }
                continue;
            }
            let Some(full) = b.full else {
                if far <= FAIR_M && now.saturating_sub(b.since) >= SETTLE_MS {
                    b.full = begin(g, ped);
                    if let Some(full) = b.full.filter(|_| !std::mem::replace(&mut self.said, true)) {
                        tracing::info!("online: fight: {} (player {id}) can be fought, the copy has {full} of health", r.name);
                    }
                }
                continue;
            };
            if far > UNFAIR_M {
                g.make_passive(ped);
                *b = fresh;
                continue;
            }
            let Some((has, most)) = g.health_of(ped) else { continue };
            if has >= full {
                b.full = Some(has);
                if b.wounded.is_some_and(|w| now.saturating_sub(w) >= CALM_MS) {
                    b.wounded = None;
                    peds.remake(id);
                }
                continue;
            }
            // It lost some: whose doing, and all of it back.
            let named = g.hurt_by(ped, me);
            g.forget_hurt(ped);
            let died = has <= 0 || g.is_dead(ped);
            if died {
                peds.lost(id, now);
            } else {
                g.set_health(ped, full, None);
                b.full = g.health_of(ped).map(|h| h.0);
            }
            let loss = full - has.max(0);
            if loss < LEAST {
                continue;
            }
            let Some((kind, weapon)) = acts.did(now, at, it, named) else {
                self.others += 1;
                if often(self.others) {
                    tracing::info!("online: fight: {}'s copy lost {loss} by no blow or shot of ours: not told ({} so far)", r.name, self.others);
                }
                continue;
            };
            peds.struck(id, now);
            let (mut damage, mut down) = (loss, false);
            if kind == Kind::Blow {
                if b.struck.is_some_and(|s| now.saturating_sub(s) < SAME_BLOW_MS) && !died {
                    continue;
                }
                b.struck = Some(now);
                if !died && has <= most / 3 + 1 {
                    (damage, down) = (loss.min(HARD), has <= KNOCKED_OUT);
                    b.wounded = Some(now);
                } else if b.wounded.is_some() {
                    b.wounded = Some(now);
                }
            }
            let hit = Hit { victim: id, weapon, damage: damage.min(u16::MAX as i32) as u16, kind, down };
            out.push(Outgoing::Event { event: EVENT_HIT, data: hit.encode() });
            self.hits += 1;
            if often(self.hits) {
                tracing::info!(
                    "online: fight: we hit {} (player {id}): {damage} by a {} with {weapon:#010x} (the copy had {full}, then {has}; the game names us: {named}; {} so far)",
                    r.name,
                    if kind == Kind::Blow { "blow" } else { "shot" },
                    self.hits
                );
            }
        }
    }
}

/// Makes it someone to fight, as whole as the game lets it be: what it has then.
fn begin(g: &mut impl Game, ped: Entity) -> Option<i32> {
    let (_, most) = g.health_of(ped).filter(|h| h.0 > 0)?;
    g.make_fair(ped);
    g.set_health(ped, most, None);
    g.health_of(ped).map(|h| h.0).filter(|&h| h > 0)
}
