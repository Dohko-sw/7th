//! Ladders ([`crate::plan::Stair::ladder`]): how one leans in what it takes of the floor, and the
//! way a body goes along it. Centimetres, in the plan; where nothing else is said, in the ladder's own
//! rectangle from its middle, its bottom to the south before it is turned.

use crate::plan::{LADDER, Plan, SLAB, Stair};

/// Between the outer sides of its two rails.
pub const WIDE: f64 = 50.0;
/// Where it stands, and where it is when it comes to the floor above.
pub const FOOT: f64 = 0.0;
pub const TOP: f64 = 40.0;
/// Its rails go on so high over that floor, to hold on to.
pub const GRIP: f64 = 90.0;
/// From one rung to the next, about.
pub const RUNG: f64 = 28.0;

/// The middle of a body that climbs is so far before the rungs.
const BODY: f64 = 34.0;
/// Where one stands before it, and past the edge above: clear of it, of the hole and of the rail.
pub const BEFORE: f64 = 62.0;
pub const BEYOND: f64 = 45.0;

/// A ladder one climbs, and the four places a body goes by, from below to above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Climb {
    /// The storey it starts on, 0 the ground's, and how high its floor and the next one are over the
    /// ground's.
    pub storey: usize,
    pub low: i32,
    pub high: i32,
    /// Standing before it, on the first rung, out of the hole, and standing above.
    pub way: [[f64; 2]; 4],
    /// Who climbs looks that way, as [`Stair::turn`]: to the north at 0.
    pub turn: i32,
}

/// A point of its rectangle, in the plan.
pub fn at(s: &Stair, q: [f64; 2]) -> [f64; 2] {
    let (sin, cos) = f64::from(s.turn).to_radians().sin_cos();
    [f64::from(s.at[0]) + q[0] * cos - q[1] * sin, f64::from(s.at[1]) + q[0] * sin + q[1] * cos]
}

/// Where one steps off it, on the floor above.
pub fn off(s: &Stair) -> [f64; 2] {
    at(s, [0.0, f64::from(LADDER[1]) * 0.5 + BEYOND])
}

/// What has to be free above for that: as wide as it is, from the edge on.
pub fn landing(s: &Stair) -> [[f64; 2]; 4] {
    let (half, edge) = (WIDE * 0.5, f64::from(LADDER[1]) * 0.5);
    [[-half, edge + 2.0], [half, edge + 2.0], [half, edge + BEYOND + 25.0], [-half, edge + BEYOND + 25.0]].map(|q| at(s, q))
}

/// All of a home that lead somewhere.
pub fn climbs(plan: &Plan) -> Vec<Climb> {
    let storeys = std::iter::once((plan.height, &plan.stairs)).chain(plan.above.iter().map(|s| (s.height, &s.stairs)));
    let all = storeys.take(plan.above.len()).enumerate().flat_map(|(n, (height, stairs))| {
        let low = plan.base(n);
        stairs.iter().filter(|s| s.ladder).map(move |s| Climb {
            storey: n,
            low,
            high: low + height + SLAB,
            way: [[0.0, -BEFORE], [0.0, FOOT - BODY], [0.0, TOP - BODY], [0.0, f64::from(LADDER[1]) * 0.5 + BEYOND]].map(|q| at(s, q)),
            turn: s.turn,
        })
    });
    all.collect()
}

impl Climb {
    /// Where the feet are, so far of the way up: 0 standing below, 1 standing above.
    pub fn feet(&self, k: f64) -> [f64; 3] {
        let (low, high) = (f64::from(self.low), f64::from(self.high));
        // A hand over the floor above before one goes on to it: never in it.
        const OVER: f64 = 6.0;
        let z = [low, low, high + OVER, high];
        let p: [[f64; 3]; 4] = std::array::from_fn(|i| [self.way[i][0], self.way[i][1], z[i]]);
        let far = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
        let long = [far(p[0], p[1]), far(p[1], p[2]), far(p[2], p[3])];
        let mut left = k.clamp(0.0, 1.0) * long.iter().sum::<f64>();
        for i in 0..3 {
            if left <= long[i] || i == 2 {
                let t = (left / long[i].max(1e-6)).min(1.0);
                return std::array::from_fn(|k| p[i][k] + (p[i + 1][k] - p[i][k]) * t);
            }
            left -= long[i];
        }
        p[3]
    }

    /// Its length, from standing below to standing above.
    pub fn long(&self) -> f64 {
        let up = f64::from(self.high - self.low);
        up + BEFORE - BODY + BEYOND + BODY
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Flight, Storey};

    #[test]
    fn a_body_goes_up_through_the_hole_and_never_in_the_floor() {
        for (turn, height) in [(0, 280), (90, 220), (-37, 600)] {
            let s = Stair { at: [120, -40], turn, flight: Flight::Straight, wide: 80, finish: 16, ladder: true };
            let p = Plan { height, stairs: vec![s], above: vec![Storey::from(Plan::default())], ..Plan::default() };
            let [c] = climbs(&p)[..] else { panic!() };
            assert_eq!((c.storey, c.low, c.high), (0, 0, height + SLAB));
            let (first, last) = (c.feet(0.0), c.feet(1.0));
            assert!(first[2] == 0.0 && (last[2] - f64::from(c.high)).abs() < 1e-9);
            let o = off(&s);
            assert!((o[0] - last[0]).hypot(o[1] - last[1]) < 1e-9);
            let hole = p.wells(1)[0];
            let mut z = 0.0;
            for i in 0..=200 {
                let q = c.feet(f64::from(i) / 200.0);
                assert!(q[2] >= z - 6.1, "up only");
                z = q[2];
                // Any of the body, 1.8 m high, is level with the slab: it is in the hole.
                let slab = [f64::from(height), f64::from(c.high)];
                if q[2] < slab[1] - 1e-9 && q[2] + 180.0 > slab[0] {
                    assert!(crate::hollow::holds(&hole, [q[0], q[1]]), "{turn} {height}: {q:?}");
                }
            }
            assert!(!crate::hollow::holds(&hole, [first[0], first[1]]) && !crate::hollow::holds(&hole, [last[0], last[1]]));
        }
    }

    #[test]
    fn a_ladder_to_nowhere_and_stairs_are_not_climbed() {
        let s = Stair { at: [0, 0], turn: 0, flight: Flight::Straight, wide: 80, finish: 16, ladder: true };
        assert!(climbs(&Plan { stairs: vec![s], ..Plan::default() }).is_empty());
        let up = vec![Storey::from(Plan::default())];
        assert!(climbs(&Plan { stairs: vec![Stair { ladder: false, ..s }], above: up, ..Plan::default() }).is_empty());
    }
}
