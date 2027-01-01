//! What the others do to the player: the hits the server passed on, done to the player's own body
//! once each, by the game's own command for it, which plays the reaction from where it came and
//! gives the health part of it (armour counts). What it left out is set (FasterMP's `settle_hit`,
//! VI:MP's `HurtCheck`): it never kills, and may take less.

use super::*;
use seventh_proto::fight::{Hit, SAFE_MS};

/// Knocked down: up again after this, and not down again before that.
const DOWN_MS: u64 = 2_500;
const SPARED_MS: u64 = 3_000;
/// The player's health is told this often at most; a death at once.
const TELL_MS: u64 = 500;

/// The HEALTH node.
#[derive(Debug, Default)]
pub struct Vital {
    dead: bool,
    health: Option<i16>,
    at: u64,
}

impl Vital {
    /// What to tell now; `health`: as the game has it, if it says.
    pub fn tell(&mut self, now: u64, dead: bool, health: Option<i32>) -> Option<Vec<u8>> {
        let health = if dead { Some(0) } else { health.map(|h| h.clamp(1, i16::MAX as i32) as i16) };
        let turned = dead != self.dead;
        let due = health.is_some() && health != self.health && now.saturating_sub(self.at) >= TELL_MS;
        if !turned && !due {
            return None;
        }
        if turned {
            tracing::info!("online: the player {}", if dead { "died" } else { "is alive again" });
        }
        *self = Vital { dead, health, at: now };
        Some(seventh_proto::health(health.unwrap_or(-1), dead))
    }
}

#[derive(Debug, Default)]
pub(super) struct Own {
    ped: Option<Entity>,
    /// At the last look, everything the hits did included.
    health: Option<i32>,
    dead: bool,
    /// Alive again since.
    back: Option<u64>,
    down: Option<u64>,
    spared: u64,
    hits: u32,
    given_back: u32,
}

impl Own {
    /// Before the hits of this frame. What a copy did here by itself is given back: its player's
    /// hits come from the server.
    pub(super) fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, dead: bool, copies: &[Entity]) {
        if self.dead && !dead {
            self.back = Some(now);
        }
        self.dead = dead;
        if self.ped != Some(ped) {
            (self.ped, self.health) = (Some(ped), None);
        }
        if self.down.is_some_and(|at| dead || now.saturating_sub(at) >= DOWN_MS) {
            self.rise(g, now);
        }
        let has = g.health_of(ped).map(|h| h.0).filter(|&h| h > 0 && !dead);
        if let (Some(had), Some(is)) = (self.health, has)
            && is < had
            && copies.iter().any(|&c| g.hurt_by(ped, c))
        {
            g.set_health(ped, had, None);
            g.forget_hurt(ped);
            self.health = Some(had);
            self.given_back += 1;
            if often(self.given_back) {
                tracing::info!("online: fight: a copy took {} from us by itself: given back ({} so far)", had - is, self.given_back);
            }
            return;
        }
        self.health = has;
    }

    fn rise(&mut self, g: &mut impl Game, now: u64) {
        if self.down.take().is_some() {
            self.spared = now + SPARED_MS;
            if let Some(ped) = self.ped.filter(|_| !self.dead) {
                g.get_up(ped);
            }
        }
    }

    /// Someone struck the player.
    pub(super) fn take(&mut self, g: &mut impl Game, now: u64, ped: Entity, (name, by): (&str, Option<Entity>), hit: &Hit) {
        let safe = self.back.is_some_and(|at| now.saturating_sub(at) < SAFE_MS);
        let Some((had, _)) = g.health_of(ped).filter(|h| h.0 > 0 && !self.dead && !safe && !g.is_dead(ped)) else { return };
        // The vest lent in an activity is ours: the game knows nothing of it, but plays the hit.
        let damage = crate::heist::through(hit.damage as i32);
        let worn = g.armour(ped);
        g.hurt(ped, damage.max(1), by, hit.weapon);
        let is = g.health_of(ped).map_or(had, |h| h.0);
        let left = if worn - g.armour(ped) < 1.0 {
            (had - damage).max(0)
        } else if is <= 1 {
            // Through the armour, and more than there was.
            0
        } else {
            is
        };
        if left != is {
            g.set_health(ped, left, by.filter(|_| left == 0));
        }
        // It names the copy: any later loss would pass for the copy's.
        g.forget_hurt(ped);
        self.health = g.health_of(ped).map(|h| h.0).filter(|&h| h > 0);
        self.hits += 1;
        if often(self.hits) || left == 0 {
            tracing::info!(
                "online: fight: {name} hit us: {damage} by a {} with {:#010x}, health {had} -> {left} (the game left {is}; {} so far){}",
                if hit.kind == Kind::Blow { "blow" } else { "shot" },
                hit.weapon,
                self.hits,
                if left == 0 { ": killed" } else { "" }
            );
        }
        if hit.down && left > 0 && self.down.is_none() && now >= self.spared && !g.gait(ped).in_vehicle {
            g.knock_down(ped, DOWN_MS as u32);
            self.down = Some(now);
        }
    }

    pub(super) fn clear(&mut self, g: &mut impl Game) {
        if self.ped.is_some_and(|p| g.entity_exists(p)) {
            self.rise(g, 0);
        }
        *self = Own::default();
    }
}
