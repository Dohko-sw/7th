//! Whether a body gets from one place of a floor to another, whichever way its walls run: what
//! makes a way up by itself asks it first. The ready-made interiors have their own, on straight walls.

use super::geo::{self, P, p};
use crate::plan::{Hole, Plan};

const STEP: f64 = 10.0;
/// Half of the narrowest door one goes through, whatever it is drawn.
const DOOR: f64 = 55.0;

/// The floor as squares; those where no one's middle can be are shut.
#[derive(Clone)]
pub struct Ground {
    low: P,
    size: [usize; 2],
    half: f64,
    pub shut: Vec<bool>,
}

impl Ground {
    /// Its walls with the doors between rooms open. `half`: of what a passage must have.
    pub fn new(floor: &Plan, half: f64) -> Ground {
        let ends = || floor.walls.iter().flat_map(|w| [p(w.a), p(w.b)]);
        let side = |k: usize| (ends().map(|e| e[k]).fold(f64::MAX, f64::min), ends().map(|e| e[k]).fold(f64::MIN, f64::max));
        let all = [side(0), side(1)];
        let size = all.map(|(a, b)| if b > a { ((b - a) / STEP) as usize + 1 } else { 1 });
        let mut g = Ground { low: [all[0].0.min(1e6), all[1].0.min(1e6)], size, half, shut: vec![false; size[0] * size[1]] };
        for (i, w) in floor.walls.iter().enumerate() {
            let (a, b) = (p(w.a), p(w.b));
            let (u, long) = (geo::unit(geo::sub(b, a)), geo::far(a, b));
            let mut doors: Vec<[f64; 2]> = (floor.openings.iter())
                .filter(|o| o.wall == i && o.kind != Hole::Window && o.sill == 0)
                .map(|o| (f64::from(o.at), (f64::from(o.wide) * 0.5).max(DOOR)))
                .map(|(at, half)| [at - half, at + half])
                .collect();
            doors.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let off = geo::mul(geo::left(u), f64::from(w.thick) * 0.5);
            let mut piece = |from: f64, to: f64| {
                if to > from {
                    let (c, d) = (geo::add(a, geo::mul(u, from)), geo::add(a, geo::mul(u, to)));
                    g.close(&[geo::sub(c, off), geo::sub(d, off), geo::add(d, off), geo::add(c, off)]);
                }
            };
            let mut from = 0.0;
            for d in doors {
                piece(from, d[0]);
                from = d[1].max(from);
            }
            piece(from, long);
        }
        g
    }

    pub fn place(&self, cell: usize) -> P {
        [self.low[0] + (cell % self.size[0]) as f64 * STEP, self.low[1] + (cell / self.size[0]) as f64 * STEP]
    }

    pub fn cells(&self) -> usize {
        self.shut.len()
    }

    /// The squares no further than `by` from a shape without hollows, its points turning left.
    pub fn near(&self, shape: &[P], by: f64) -> Vec<usize> {
        let span = |k: usize| {
            let v = || shape.iter().map(|q| q[k]);
            let cell = |v: f64| ((v - self.low[k]) / STEP).clamp(0.0, self.size[k] as f64);
            (cell(v().fold(f64::MAX, f64::min) - by) as usize)..((cell(v().fold(f64::MIN, f64::max) + by) as usize + 1).min(self.size[k]))
        };
        let n = shape.len();
        let close = |q: P| {
            let mut inside = true;
            for i in 0..n {
                let (a, b) = (shape[i], shape[(i + 1) % n]);
                inside &= geo::cross(geo::sub(b, a), geo::sub(q, a)) >= 0.0;
                if geo::away(a, b, q) < by {
                    return true;
                }
            }
            inside
        };
        let (xs, ys) = (span(0), span(1));
        ys.flat_map(|y| xs.clone().map(move |x| y * self.size[0] + x)).filter(|c| close(self.place(*c))).collect()
    }

    pub fn close(&mut self, shape: &[P]) {
        for c in self.near(shape, self.half) {
            self.shut[c] = true;
        }
    }

    /// The free square nearest to a point, when there is one so near.
    pub fn at(&self, q: P, near: f64) -> Option<usize> {
        let around = self.near(&[q, geo::add(q, [0.1, 0.0]), geo::add(q, [0.0, 0.1])], near);
        around.into_iter().filter(|c| !self.shut[*c]).min_by(|a, b| geo::far(self.place(*a), q).total_cmp(&geo::far(self.place(*b), q)))
    }

    /// All one gets to from there.
    pub fn from(&self, start: usize) -> Vec<bool> {
        let [wide, high] = self.size;
        let mut seen = vec![false; self.shut.len()];
        let mut next = vec![start];
        while let Some(c) = next.pop() {
            if self.shut[c] || std::mem::replace(&mut seen[c], true) {
                continue;
            }
            let (x, y) = (c % wide, c / wide);
            next.extend([(x > 0, c.wrapping_sub(1)), (x + 1 < wide, c + 1), (y > 0, c.wrapping_sub(wide)), (y + 1 < high, c + wide)].into_iter().filter(|b| b.0).map(|b| b.1));
        }
        seen
    }

    /// Every square out of what `has` holds is shut too.
    pub fn only(&mut self, has: impl Fn(P) -> bool) {
        for c in 0..self.shut.len() {
            self.shut[c] = self.shut[c] || !has(self.place(c));
        }
    }

    /// What stands on the floor there and is as high as a step at least.
    pub fn furnish(&mut self, floor: &Plan, sizes: &super::Sizes) {
        for i in &floor.items {
            let b = sizes.body(i);
            if b.bottom() < 190.0 && b.top() > 20.0 {
                self.close(&b.corners());
            }
        }
    }
}
