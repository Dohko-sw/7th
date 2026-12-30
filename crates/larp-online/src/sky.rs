//! The hour and the weather of the server, the same in every game. Changing from one weather to
//! another a part at a time is after FasterMP (GPL-3.0-or-later).

use seventh_proto::world::Sky;

use crate::natives::Game;

const DAY_MIN: i32 = 24 * 60;
/// The game's own clock stands still online (put right 200 times in a quarter of an hour, each time
/// by two of its minutes, and the shadows jumped with it): it is carried on from here, a few of its
/// seconds at a time, so that the sun goes evenly. Further off than this, it is said in the log.
const OFF_MIN: i32 = 2;
const CLOCK_EVERY_MS: u64 = 100;
const MIX_EVERY_MS: u64 = 100;
/// The game's scripts, or a loading, may have changed it.
const CHECK_EVERY_MS: u64 = 3_000;

#[derive(Default)]
pub struct Skies {
    clock_at: u64,
    put_right: u32,
    /// The second of the day the game was last given.
    given: Option<u32>,
    at: u64,
    /// The weather it is, and what the game calls it once that is known.
    set: Option<(u32, Option<(u32, u32)>)>,
    /// Two weathers at once do not work in this game: from the one to the other in a moment.
    blunt: bool,
}

impl Skies {
    /// Once a frame. `t`: the shared clock; `inside`: in an interior, which has its own ([`crate::house::night`]).
    pub fn step(&mut self, g: &mut impl Game, now: u64, sky: Option<&Sky>, t: Option<u32>, inside: bool) {
        if inside {
            (self.set, self.at, self.clock_at, self.given) = (None, 0, 0, None);
            return;
        }
        let (Some(sky), Some(t)) = (sky, t) else { return };
        if now >= self.clock_at {
            self.clock_at = now + CLOCK_EVERY_MS;
            self.clock(g, sky.second_at(t));
        }
        if now >= self.at {
            self.weather(g, now, sky, sky.part_at(t));
        }
    }

    fn clock(&mut self, g: &mut impl Game, second: u32) {
        let Some((h, m)) = g.clock() else { return };
        let off = (h * 60 + m - second as i32 / 60).rem_euclid(DAY_MIN);
        let off = off.min(DAY_MIN - off);
        if off > 0 || self.given != Some(second) {
            g.set_day_second(second);
            self.given = Some(second);
        }
        if off >= OFF_MIN {
            self.put_right += 1;
            if self.put_right == 1 || self.put_right.is_multiple_of(200) {
                tracing::info!("online: sky: {:02}:{:02} for everyone, it was {h:02}:{m:02} here ({} times)", second / 3_600, second / 60 % 60, self.put_right);
            }
        }
    }

    fn weather(&mut self, g: &mut impl Game, now: u64, sky: &Sky, part: f32) {
        if part > 0.0 && part < 1.0 && !self.blunt {
            if g.mix_weather(sky.from, sky.to, part) {
                (self.set, self.at) = (None, now + MIX_EVERY_MS);
                return;
            }
            tracing::info!("online: sky: the game does not go from one weather to another by parts");
            self.blunt = true;
        }
        let want = if part < 0.5 { sky.from } else { sky.to };
        // Soon again after a change, for what the game calls it; and one that begins is not waited for.
        self.at = now + MIX_EVERY_MS;
        match self.set {
            Some((is, None)) if is == want => self.set = Some((is, g.weather())),
            Some((is, Some(name))) if is == want && g.weather() == Some(name) => {
                if part >= 1.0 {
                    self.at = now + CHECK_EVERY_MS;
                }
            }
            _ => {
                g.set_weather(want);
                self.set = Some((want, None));
                tracing::info!("online: sky: weather {want:08x}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::world::WEATHERS;

    const CLEAR: u32 = WEATHERS[1].1;
    const RAIN: u32 = WEATHERS[6].1;

    fn sky() -> Sky {
        Sky { clock: 0, second: 12 * 3_600, minute_ms: 2_000, from: CLEAR, to: RAIN, since: 10_000, lasts: 40_000 }
    }

    fn run(s: &mut Skies, g: &mut FakeGame, sky: &Sky, from: u64, to: u64, inside: bool) {
        (from..to).step_by(20).for_each(|t| s.step(g, t, Some(sky), Some(t as u32), inside));
    }

    #[test]
    fn everyone_goes_from_the_same_weather_to_the_same() {
        let (mut g, mut s) = (FakeGame::in_world(), Skies::default());
        run(&mut s, &mut g, &sky(), 0, 10_000, false);
        assert_eq!(g.sky, (CLEAR, CLEAR, 0.0));
        run(&mut s, &mut g, &sky(), 10_000, 30_020, false);
        assert!(g.sky.0 == CLEAR && g.sky.1 == RAIN && (g.sky.2 - 0.5).abs() < 0.01, "{:?}", g.sky);
        run(&mut s, &mut g, &sky(), 30_020, 51_000, false);
        assert_eq!(g.sky, (RAIN, RAIN, 0.0));
        // A script of the game's, then the way out of a home, which clears it.
        g.sky = (CLEAR, CLEAR, 0.0);
        run(&mut s, &mut g, &sky(), 51_000, 58_000, false);
        assert_eq!(g.sky.1, RAIN);
        g.sky = (1, 1, 0.0);
        run(&mut s, &mut g, &sky(), 58_000, 70_000, true);
        assert_eq!(g.sky.1, 1, "left alone inside");
        run(&mut s, &mut g, &sky(), 70_000, 70_040, false);
        assert_eq!(g.sky.1, RAIN);
    }

    #[test]
    fn a_game_that_does_not_mix_them_changes_half_way() {
        let (mut g, mut s) = (FakeGame::in_world(), Skies::default());
        g.no_mix = true;
        run(&mut s, &mut g, &sky(), 0, 28_000, false);
        assert_eq!(g.sky.1, CLEAR);
        run(&mut s, &mut g, &sky(), 28_000, 34_000, false);
        assert_eq!(g.sky, (RAIN, RAIN, 0.0));
    }

    #[test]
    fn the_clock_is_put_right_when_it_is_away() {
        let (mut g, mut s) = (FakeGame::in_world(), Skies::default());
        g.clock = Some((9, 0));
        run(&mut s, &mut g, &sky(), 0, 1_000, false);
        assert_eq!(g.clock, Some((12, 0)));
        // One that stands still is carried on, never by more than a minute.
        let mut last = 0;
        for t in (1_000..21_000).step_by(20) {
            s.step(&mut g, t, Some(&sky()), Some(t as u32), false);
            let (h, m) = g.clock.unwrap();
            let is = h * 60 + m;
            assert!(t == 1_000 || (0..=1).contains(&(is - last)), "{is} after {last}");
            last = is;
        }
        assert_eq!(g.clock, Some((12, 10)));
        let night = Sky { second: 86_399, ..sky() };
        g.clock = Some((0, 0));
        run(&mut s, &mut g, &night, 0, 1_000, false);
        assert_eq!(g.clock, Some((0, 0)));
    }
}
