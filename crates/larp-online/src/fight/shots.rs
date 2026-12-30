//! The others' shots: the weapon the copy holds fires, without damage, to where its player shot. The
//! game makes the flash, the sound, the tracer and what it does to a wall.
//!
//! A bullet made between two places looks the same, but its weapon is made for it alone and gone
//! with it, and its sound is cut short (heard so in the game, 2026-12-30). It stays for a copy whose
//! weapon is not in its hand yet, and for a game where the copies' weapons do not fire: the first
//! shots are looked at, and each that did not come is made up for by a bullet.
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
/// The game says that a ped fires a frame or two after it was asked.
const SEEN_MS: u64 = 60;
const MISSES: u8 = 3;
const ROUNDS: i32 = 30;
/// Police this soon after a shot of someone else's, the player having done nothing.
const BLAMED_MS: u64 = 5_000;

/// How a copy is made to fire: with the weapon as it has it, with rounds in it, or not at all.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Way {
    #[default]
    Empty,
    Loaded,
    Bullet,
}

/// One the copy was asked for, not seen yet.
#[derive(Debug)]
struct Asked {
    at: u64,
    by: Entity,
    from: [f32; 3],
    to: [f32; 3],
    weapon: u32,
}

#[derive(Debug, Default)]
pub(super) struct Shots {
    way: Way,
    /// The copies do fire that way.
    sure: bool,
    misses: u8,
    asked: Vec<Asked>,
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
        let from = [p[0] + dx * out, p[1] + dy * out, p[2] + HAND_UP_M];
        let held = self.way != Way::Bullet && g.held_weapon(by) == Some(weapon);
        if held && self.way == Way::Loaded {
            g.raise_rounds(by, weapon, ROUNDS);
        }
        let fires = held && g.fire(by, to);
        if !fires {
            g.show_shot(by, from, to, weapon);
        } else if !self.sure {
            self.asked.push(Asked { at: now, by, from, to, weapon });
        }
        if !std::mem::replace(&mut self.said, true) {
            tracing::info!("online: fight: first shot of {name} shown, with {weapon:#010x}, {}", if fires { "by the copy's own weapon" } else { "as a bullet" });
        }
    }

    /// Whether the copies fired when they were asked to.
    fn check(&mut self, g: &mut impl Game, now: u64) {
        if self.asked.iter().any(|a| now > a.at && g.shooting(a.by)) {
            tracing::info!("online: fight: the copies fire their own weapons ({:?})", self.way);
            self.sure = true;
            self.asked.clear();
            return;
        }
        let late: Vec<Asked> = self.asked.extract_if(.., |a| now.saturating_sub(a.at) >= SEEN_MS).collect();
        for a in late {
            if g.entity_exists(a.by) {
                g.show_shot(a.by, a.from, a.to, a.weapon);
            }
            self.misses += 1;
            if self.misses >= MISSES && self.way != Way::Bullet {
                (self.way, self.misses) = (if self.way == Way::Empty { Way::Loaded } else { Way::Bullet }, 0);
                tracing::info!("online: fight: the copies' weapons do not fire so: {:?} from now on", self.way);
            }
        }
    }

    /// `quiet`: the player neither fires nor strikes.
    pub(super) fn step(&mut self, g: &mut impl Game, now: u64, me: Entity, quiet: bool) {
        if !self.asked.is_empty() {
            self.check(g, now);
        }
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
        // What was found out of the game stays.
        *self = Shots { way: self.way, sure: self.sure, ..Shots::default() };
    }
}
