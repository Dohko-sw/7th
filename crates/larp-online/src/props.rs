//! Objects of the game's that stand in the city, in this game only: money ([`crate::cash`]), what
//! lies around Jason and Lucia ([`crate::deal`]). What is there is said by who asks for them; what
//! did not change is not made again, and what only moved is moved.

use crate::house::scene::{Coming, gone, step};
use crate::natives::{Entity, Game};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    pub model: u64,
    pub at: [f32; 3],
    pub turn: f32,
    /// One bumps into it.
    pub solid: bool,
}

#[derive(Debug)]
struct Thing {
    place: Place,
    coming: Coming,
    seen: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Props {
    all: Vec<Thing>,
    doomed: Vec<(Option<u32>, Option<Entity>)>,
}

impl Props {
    pub(crate) fn set(&mut self, g: &mut dyn Game, now: u64, want: &[Place]) {
        let (stay, mut go): (Vec<Thing>, Vec<Thing>) = std::mem::take(&mut self.all).into_iter().partition(|t| want.contains(&t.place));
        self.all = stay;
        for p in want {
            if self.all.iter().any(|t| t.place == *p) {
                continue;
            }
            let other = go.iter().position(|t| t.place.model == p.model && t.coming != Coming::Bad);
            let thing = match other.map(|i| go.remove(i)) {
                Some(t) => {
                    if let Coming::Standing(e) = t.coming {
                        g.place_object(e, p.at, p.turn, p.solid);
                    }
                    Thing { place: *p, ..t }
                }
                None => Thing { place: *p, coming: Coming::Loading(now), seen: false },
            };
            self.all.push(thing);
        }
        self.doomed.extend(go.into_iter().filter_map(|t| match t.coming {
            Coming::Making(ticket) => Some((Some(ticket), None)),
            Coming::Standing(e) => Some((None, Some(e))),
            _ => None,
        }));
    }

    pub(crate) fn step(&mut self, g: &mut dyn Game, now: u64) {
        self.doomed.retain_mut(|(ticket, entity)| gone(g, ticket, entity) == Some(false));
        for t in &mut self.all {
            step(&mut t.coming, t.place.model, t.place.at, t.place.turn, t.place.solid, now, g);
            if let (Coming::Standing(e), false) = (t.coming, t.seen) {
                g.show_from_afar(e);
                t.seen = true;
            }
        }
    }

    /// How many of them stand in this game.
    #[cfg(test)]
    pub(crate) fn there(&self, g: &crate::remotes::fake::FakeGame) -> usize {
        self.all.iter().filter(|t| matches!(t.coming, Coming::Standing(e) if g.existing.contains(&e))).count()
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty() && self.doomed.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    #[test]
    fn what_moved_is_moved_and_what_goes_is_taken_away() {
        let (mut g, mut p, mut now) = (FakeGame::in_world(), Props::default(), 0);
        let place = |model, x: f32| Place { model, at: [x, 0.0, 0.0], turn: 0.0, solid: false };
        let mut pass = |g: &mut FakeGame, p: &mut Props, want: &[Place]| {
            p.set(g, now, want);
            for _ in 0..40 {
                now += 16;
                p.step(g, now);
            }
            (p.there(g), g.next_handle)
        };
        let (n, made) = pass(&mut g, &mut p, &[place(7, 1.0), place(7, 2.0), place(8, 3.0)]);
        assert_eq!(n, 3);
        assert_eq!(pass(&mut g, &mut p, &[place(7, 1.0), place(7, 5.0), place(8, 3.0)]), (3, made), "the same one, elsewhere");
        assert_eq!((pass(&mut g, &mut p, &[place(7, 5.0)]), g.deleted.len()), ((1, made), 2));
        assert_eq!((pass(&mut g, &mut p, &[place(9, 5.0)]).0, pass(&mut g, &mut p, &[]).0, p.is_empty()), (1, 0, true));
    }
}
