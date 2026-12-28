//! The outdoors kept out of an interior: only its own lamps light it. What we make stops neither
//! the sun nor the wind, so while the player is inside there is none of either, nor rain
//! ([`Game::indoors`]), and it is the middle of the night, for the glow of the sky. In their own game
//! only, and all of it is put back when they leave, whichever way they do.

use crate::natives::Game;

const HOUR: i32 = 0;
const LOOK_EVERY_MS: u64 = 1_000;

#[derive(Default)]
pub struct Night {
    /// The hour and the minute it was outside.
    was: Option<(i32, i32)>,
    look_at: u64,
    indoors: bool,
}

impl Night {
    /// Once a frame, whatever happens: `inside` is all it goes by, so there is one way out of it.
    pub fn step(&mut self, g: &mut impl Game, now: u64, inside: bool) {
        if inside != self.indoors {
            self.indoors = inside;
            g.indoors(inside);
        }
        match (inside, self.was) {
            (true, None) => {
                // A clock that cannot be read could not be put back.
                let Some(was) = g.clock() else { return };
                tracing::info!("online: home: night inside; it was {:02}:{:02}", was.0, was.1);
                self.was = Some(was);
                g.hold_clock(true);
                g.set_clock(HOUR, 0);
                self.look_at = now + LOOK_EVERY_MS;
            }
            (true, Some(_)) if now >= self.look_at => {
                self.look_at = now + LOOK_EVERY_MS;
                // The game's own scripts, or another part of it, may set it.
                if g.clock().is_some_and(|c| c.0 != HOUR) {
                    g.hold_clock(true);
                    g.set_clock(HOUR, 0);
                }
            }
            (false, Some((hour, minute))) => {
                self.was = None;
                g.set_clock(hour, minute);
                g.hold_clock(false);
                tracing::info!("online: home: {hour:02}:{minute:02} again outside");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    #[test]
    fn it_is_night_inside_and_the_clock_is_as_it_was_outside() {
        let mut g = FakeGame::in_world();
        let mut n = Night::default();
        g.clock = Some((14, 35));
        n.step(&mut g, 0, false);
        assert_eq!((g.clock, g.clock_held), (Some((14, 35)), false));
        n.step(&mut g, 16, true);
        assert_eq!((g.clock, g.clock_held, g.indoors), (Some((0, 0)), true, true));
        // Something else sets it.
        g.clock = Some((9, 0));
        n.step(&mut g, 2_000, true);
        assert_eq!(g.clock, Some((0, 0)));
        n.step(&mut g, 2_016, false);
        assert_eq!((g.clock, g.clock_held, g.indoors), (Some((14, 35)), false, false));
        g.clock = Some((15, 0));
        n.step(&mut g, 4_000, false);
        assert_eq!(g.clock, Some((15, 0)), "ours only inside");
    }

    #[test]
    fn a_clock_that_cannot_be_read_is_left_alone() {
        let mut g = FakeGame::in_world();
        let mut n = Night::default();
        n.step(&mut g, 0, true);
        assert!(g.indoors, "the rest does not wait for it");
        n.step(&mut g, 16, false);
        assert_eq!((g.clock, g.clock_held), (None, false));
    }
}
