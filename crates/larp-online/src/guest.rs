//! The player beside someone. The vehicle is a copy, on its owner's line whatever is in its way
//! here, and this street's cars are not all where the driver's are: so while the player is carried
//! it goes through them, and no collision of this game's hurts the player. What happens to the
//! vehicle is its owner's word ([`crate::condition`]).
//!
//! Two vehicles that pass through each other: `SET_ENTITY_NO_COLLISION_ENTITY`, both ways round, with
//! a last argument that holds until it is asked again with the other (FasterMP's `race.rs` and
//! `crossings.rs`, GPL-3.0-or-later).

use std::collections::BTreeSet;

use crate::crowd::Kind;
use crate::natives::{Entity, Game};

/// How far around, and how often: at 50 m/s one comes 5 m nearer between two looks.
const AROUND_M: f32 = 40.0;
const EVERY_MS: u64 = 100;

#[derive(Debug, Default)]
pub(crate) struct Guest {
    /// The player's body and what carries it.
    carried: Option<(Entity, Entity)>,
    through: BTreeSet<Entity>,
    looked_at: Option<u64>,
}

impl Guest {
    /// One frame. `car`: the copy the player sits in, not at its wheel; `copies`: the others'.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 3], car: Option<Entity>, copies: &[Entity]) {
        let to = car.map(|c| (ped, c));
        if self.carried != to {
            self.clear(g);
            self.carried = to;
            if to.is_some() {
                g.keep_seated(ped, true);
                tracing::info!("online: riding: what this game's street does to the vehicle does not count");
            }
        }
        let Some(car) = car.filter(|_| self.looked_at.is_none_or(|t| now.saturating_sub(t) >= EVERY_MS)) else { return };
        self.looked_at = Some(now);
        // It cannot be told now: those of the last look stay.
        let Some(street) = g.streets(at, AROUND_M) else { return };
        let mut near: BTreeSet<Entity> = street.iter().filter(|n| n.kind == Kind::Vehicle).map(|n| n.handle).collect();
        for &c in copies {
            if g.coords(c).is_some_and(|p| p.iter().zip(&at).map(|(a, b)| (a - b).powi(2)).sum::<f32>() < AROUND_M * AROUND_M) {
                near.insert(c);
            }
        }
        near.remove(&car);
        for &gone in self.through.difference(&near) {
            if g.entity_exists(gone) {
                g.pass_through(car, gone, false);
            }
        }
        for &c in &near {
            g.pass_through(car, c, true);
        }
        self.through = near;
    }

    /// On its own again: everything is solid.
    pub fn clear(&mut self, g: &mut impl Game) {
        let through = std::mem::take(&mut self.through);
        self.looked_at = None;
        let Some((ped, car)) = self.carried.take() else { return };
        g.keep_seated(ped, false);
        if g.entity_exists(car) {
            for c in through {
                if g.entity_exists(c) {
                    g.pass_through(car, c, false);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crowd::Near;
    use crate::remotes::fake::FakeGame;

    const ME: Entity = [0x5EED, 1];
    const CAR: Entity = [77, 0];

    #[test]
    fn what_carries_the_player_goes_through_the_street_and_is_solid_after() {
        let mut g = FakeGame::in_world();
        let (a, b, theirs) = ([1, 1], [2, 2], [3, 3]);
        for c in [CAR, a, b, theirs] {
            g.add_vehicle(c, 5, [2.0, 0.0, 10.0]);
        }
        let near = |handle| Near { handle, ..crate::street::tests::a_car() };
        g.street = vec![near(CAR), near(a)];
        let at = [0.0, 0.0, 10.0];
        let mut s = Guest::default();
        s.step(&mut g, 1000, ME, at, None, &[theirs]);
        assert!(g.through.is_empty() && g.seated_fast.is_empty(), "on foot, or driving");
        s.step(&mut g, 1016, ME, at, Some(CAR), &[theirs]);
        assert_eq!(g.through, [(CAR, a), (CAR, theirs)].into(), "never itself");
        assert!(g.seated_fast.contains(&ME));
        // Another comes, one is left behind.
        g.street = vec![near(b)];
        g.coords.insert(theirs, [90.0, 0.0, 10.0]);
        s.step(&mut g, 1032, ME, at, Some(CAR), &[theirs]);
        assert_eq!(g.through.len(), 2, "not every frame");
        s.step(&mut g, 1120, ME, at, Some(CAR), &[theirs]);
        assert_eq!(g.through, [(CAR, b)].into());
        s.step(&mut g, 1136, ME, at, None, &[theirs]);
        assert!(g.through.is_empty() && g.seated_fast.is_empty());
    }
}
