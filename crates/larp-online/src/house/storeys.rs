//! How far each storey of an interior is there while an editor goes from one to another: the one
//! that comes drops into its place and fades in, the one that goes does the reverse. Only numbers:
//! the scene moves what stands by them, and makes nothing again.

use seventh_house::plan::MOST_STOREYS;

const TAKES_MS: f32 = 350.0;
/// A frame that took longer counts for this.
const LONGEST_MS: u64 = 50;
const DROP_M: f32 = 0.6;
/// The objects of the storeys under the one shown, and their lamps.
const UNDER_ALPHA: f32 = 0.55;
const UNDER_LIGHT: f32 = 0.3;

/// Over its place by so much, and how much of it is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub lift: f32,
    pub alpha: u8,
}

impl Look {
    /// As an object is when it was just put in its place.
    pub(super) const PLACED: Look = Look { lift: 0.0, alpha: 255 };
}

pub(super) struct Storeys {
    /// The one shown in colour; none: the whole home is.
    on: Option<usize>,
    /// From 0, not there, to 1.
    here: [f32; MOST_STOREYS],
    /// From 0, under the one shown, to 1.
    tone: [f32; MOST_STOREYS],
    last: u64,
}

impl Default for Storeys {
    fn default() -> Storeys {
        Storeys { on: None, here: [1.0; MOST_STOREYS], tone: [1.0; MOST_STOREYS], last: 0 }
    }
}

impl Storeys {
    /// What is shown from now on; at once, or little by little when it was another storey.
    pub(super) fn aim(&mut self, on: Option<usize>, at_once: bool) {
        let at_once = at_once || on.is_none() || self.on.is_none();
        self.on = on;
        if at_once {
            for n in 0..MOST_STOREYS {
                (self.here[n], self.tone[n]) = self.wanted(n);
            }
        }
    }

    fn wanted(&self, n: usize) -> (f32, f32) {
        let on = self.on.unwrap_or(MOST_STOREYS);
        (f32::from(u8::from(n <= on)), f32::from(u8::from(self.on.is_none() || n == on)))
    }

    pub(super) fn step(&mut self, now: u64) {
        let by = now.saturating_sub(self.last).min(LONGEST_MS) as f32 / TAKES_MS;
        self.last = now;
        let toward = |v: f32, to: f32| v + (to - v).clamp(-by, by);
        for n in 0..MOST_STOREYS {
            let (here, tone) = self.wanted(n);
            (self.here[n], self.tone[n]) = (toward(self.here[n], here), toward(self.tone[n], tone));
        }
    }

    /// It is not of what is shown: it goes.
    pub(super) fn leaves(&self, n: usize) -> bool {
        self.on.is_some_and(|on| n > on)
    }

    pub(super) fn gone(&self, n: usize) -> bool {
        self.here[n.min(MOST_STOREYS - 1)] <= 0.0
    }

    pub(super) fn walls(&self, n: usize) -> Look {
        let here = self.here[n.min(MOST_STOREYS - 1)];
        // It comes to rest softly.
        Look { lift: DROP_M * (1.0 - here).powi(3), alpha: (255.0 * here).round() as u8 }
    }

    pub(super) fn object(&self, n: usize) -> Look {
        let tone = self.tone[n.min(MOST_STOREYS - 1)];
        let look = self.walls(n);
        Look { alpha: (f32::from(look.alpha) * (UNDER_ALPHA + (1.0 - UNDER_ALPHA) * tone)).round() as u8, ..look }
    }

    /// Of a lamp's power, how much.
    pub(super) fn light(&self, n: usize) -> f32 {
        let n = n.min(MOST_STOREYS - 1);
        self.here[n] * (UNDER_LIGHT + (1.0 - UNDER_LIGHT) * self.tone[n])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_storey_after_the_other_comes_down_softly_and_goes_the_same_way() {
        let mut s = Storeys::default();
        assert_eq!((s.walls(3), s.object(2), s.light(1)), (Look::PLACED, Look::PLACED, 1.0));
        s.aim(Some(0), false);
        assert!(s.gone(1) && !s.gone(0), "from the whole home at once");
        s.step(1_000);
        s.aim(Some(1), false);
        let mut last = s.walls(1);
        assert_eq!(last, Look { lift: DROP_M, alpha: 0 });
        for t in 1..=22 {
            s.step(1_000 + t * 16);
            let now = s.walls(1);
            assert!(now.lift <= last.lift && now.alpha >= last.alpha && last.lift - now.lift < 0.1, "{last:?} {now:?}");
            last = now;
        }
        assert_eq!((last, s.walls(0)), (Look::PLACED, Look::PLACED));
        assert_eq!((s.object(0).alpha, s.light(0), s.light(1)), (140, UNDER_LIGHT, 1.0));
        // Called back half way: no jump.
        s.aim(Some(0), false);
        assert!(s.leaves(1) && !s.gone(1));
        s.step(1_400);
        let half = s.walls(1);
        s.aim(Some(1), false);
        assert_eq!(s.walls(1), half);
        s.aim(Some(0), true);
        assert!(s.gone(1));
    }
}
