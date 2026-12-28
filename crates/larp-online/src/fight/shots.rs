//! The others' shots: a bullet of no damage from the hand of the copy to where its player shot, with
//! the weapon it holds. The game makes the flash, the sound, the tracer and what it does to a wall
//! (FasterMP's `shoot_out`: seen in the game, from the hand and from a seat).
//!
//! It is the copy's, not the player's: the police here look for a copy. And it hurts nobody: no
//! damage, the other copies take none but the player's, and the player none from the copies' group
//! while they fire (VI:MP's `meleeGuard`), for VI:MP saw such a bullet hurt all the same.

use super::*;

const SHIELD_MS: u64 = 2_500;
/// Clear of the copy's own body, and of its vehicle.
const HAND_M: f32 = 0.7;
const SEAT_M: f32 = 2.0;
const HAND_UP_M: f32 = 0.45;
/// Police this soon after a shot of someone else's, the player having done nothing.
const BLAMED_MS: u64 = 5_000;

#[derive(Debug, Default)]
pub(super) struct Shots {
    shield: Option<(Entity, u64)>,
    last: Option<u64>,
    /// The stars before it.
    stars: u8,
    said: bool,
    blamed: u32,
}

impl Shots {
    pub(super) fn show(&mut self, g: &mut impl Game, now: u64, me: Entity, (name, by, sits): (&str, Entity, bool), to: [f32; 3], weapon: u32) {
        // Anything else fired as a bullet ends the game.
        if !g.is_gun(weapon) {
            return;
        }
        let Some(p) = g.coords(by) else { return };
        if self.shield.is_none_or(|s| s.0 != me) {
            g.shield(me, true);
        }
        self.shield = Some((me, now + SHIELD_MS));
        if self.last.is_none_or(|at| now.saturating_sub(at) > BLAMED_MS) {
            self.stars = g.facts(me).stars;
        }
        self.last = Some(now);
        let (dx, dy) = (to[0] - p[0], to[1] - p[1]);
        let out = if sits { SEAT_M } else { HAND_M } / dx.hypot(dy).max(0.001);
        g.show_shot(by, [p[0] + dx * out, p[1] + dy * out, p[2] + HAND_UP_M], to, weapon);
        if !std::mem::replace(&mut self.said, true) {
            tracing::info!("online: fight: first shot of {name} shown, with {weapon:#010x}");
        }
    }

    /// `quiet`: the player neither fires nor strikes.
    pub(super) fn step(&mut self, g: &mut impl Game, now: u64, me: Entity, quiet: bool) {
        if self.shield.is_some_and(|(ped, until)| now >= until || ped != me) {
            self.clear_shield(g);
        }
        let Some(at) = self.last else { return };
        if !quiet || now.saturating_sub(at) > BLAMED_MS {
            self.last = None;
        } else {
            let stars = g.facts(me).stars;
            if stars > self.stars {
                self.blamed += 1;
                tracing::warn!("online: fight: the police came for us ({stars} star(s)) {} ms after a shot of someone else's ({} so far)", now - at, self.blamed);
                self.last = None;
            }
        }
    }

    fn clear_shield(&mut self, g: &mut impl Game) {
        if let Some((ped, _)) = self.shield.take().filter(|s| g.entity_exists(s.0)) {
            g.shield(ped, false);
        }
    }

    pub(super) fn clear(&mut self, g: &mut impl Game) {
        self.clear_shield(g);
        *self = Shots::default();
    }
}
