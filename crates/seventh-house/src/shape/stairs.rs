//! Stairs: steps on a slanted slab, a hand rail where there is no wall, and what one walks up on.
//! The body meets a ramp through the middle of the steps, flush with the floor at both ends: the
//! title's characters go up a slope without a jolt, and steps would be a dozen boxes a flight.

use super::wells::{self, RAIL, RAIL_IN, STRIP, Span, TOUCHING, Well};
use super::*;
use crate::plan::{Flight, Stair, SLAB, TREAD};

const STEP: f64 = TREAD as f64;
/// Upright, from a step's back to the underside.
const WAIST: f64 = 16.0;
/// The hand rail over the front of the steps.
const HAND: f64 = 85.0;

/// Steps one after the other, from the middle of the first one's front.
struct Run {
    at: P2,
    d: P2,
    /// The floor or the landing it starts on, and its steps.
    from: f64,
    steps: usize,
    /// How much longer the last one is.
    more: f64,
    /// It comes up to the storey above.
    last: bool,
}

/// Stairs where they stand.
pub(super) struct Laid {
    corner: P2,
    x: P2,
    size: P2,
    wide: f64,
    riser: f64,
    finish: u8,
    /// It is a ladder that goes up so much.
    ladder: Option<f64>,
    runs: Vec<Run>,
    /// The landing in its own rectangle (from and to, along x then y), how high it is, and which of
    /// its sides are open: south, east, north, west.
    landing: Option<([f64; 4], f64, [bool; 4])>,
    /// Which side of the rectangle one steps off at the top (as [`Stair::corners`] go round), and
    /// from where to where along it.
    pub(super) arrival: (usize, [f64; 2]),
}

impl Laid {
    /// `height`: of the storey it stands on.
    pub(super) fn of(s: &Stair, height: i32) -> Laid {
        let rise = height + SLAB;
        let (w, h, wide) = (s.size(rise)[0], s.size(rise)[1], f64::from(s.wide));
        let (w, h) = (f64::from(w), f64::from(h));
        let n = Stair::steps(rise).max(2) as usize;
        let (first, second) = (n - n / 2, n / 2);
        let riser = f64::from(rise) / n as f64;
        let corners = s.corners(rise);
        let x = rooms::unit(sub(corners[1], corners[0]));
        let y = left(x);
        let p = |a: f64, b: f64| along(along(corners[0], x, a), y, b);
        let back = |v: P2| [-v[0], -v[1]];
        let (turn, up_to) = (first as f64 * STEP, first as f64 * riser);
        let run = |at, d, from, steps, more, last| Run { at, d, from, steps, more, last };
        let (runs, landing, arrival) = match s.flight {
            _ if s.ladder => (Vec::new(), None, (2, [0.0, w])),
            Flight::Straight => (vec![run(p(wide * 0.5, 0.0), y, 0.0, n, 0.0, true)], None, (2, [0.0, wide])),
            Flight::Quarter => {
                let over = second as f64 * STEP;
                let runs = vec![
                    run(p(over + wide * 0.5, 0.0), y, 0.0, first, 0.0, false),
                    run(p(over, turn + wide * 0.5), back(x), up_to, second, 0.0, true),
                ];
                (runs, Some(([over, w, turn, h], up_to, [false, true, true, false])), (3, [0.0, wide]))
            }
            Flight::Half => {
                let runs = vec![
                    run(p(w - wide * 0.5, 0.0), y, 0.0, first, 0.0, false),
                    // To the edge of the well when it has a step less.
                    run(p(wide * 0.5, turn), back(y), up_to, second, turn - second as f64 * STEP, true),
                ];
                (runs, Some(([0.0, w, turn, h], up_to, [false, true, true, true])), (0, [0.0, wide]))
            }
        };
        Laid { corner: corners[0], x, size: [w, h], wide, riser, finish: s.finish, ladder: s.ladder.then_some(f64::from(rise)), runs, landing, arrival }
    }

    fn at(&self, a: f64, b: f64) -> P2 {
        along(along(self.corner, self.x, a), left(self.x), b)
    }

    pub(super) fn well(&self) -> [P2; 4] {
        let [w, h] = self.size;
        [self.at(0.0, 0.0), self.at(w, 0.0), self.at(w, h), self.at(0.0, h)]
    }

    pub(super) fn middle(&self) -> P2 {
        self.at(self.size[0] * 0.5, self.size[1] * 0.5)
    }

    /// Where one comes out at the top, along a line that goes by it.
    pub(super) fn comes_out(&self, p: P2, d: P2) -> Vec<Span> {
        let (w, (i, on)) = (self.well(), self.arrival);
        let way = rooms::unit(sub(w[(i + 1) % 4], w[i]));
        let ends = on.map(|t| sub(along(w[i], way, t), p));
        if rooms::cross(d, way).abs() > 0.3 || ends.iter().any(|r| rooms::cross(d, *r).abs() > TOUCHING + 4.0) {
            return Vec::new();
        }
        let at = ends.map(|r| r[0] * d[0] + r[1] * d[1]);
        vec![[at[0].min(at[1]), at[0].max(at[1])]]
    }

    /// Whether one comes out of them that way.
    pub(super) fn goes(&self, out: P2) -> bool {
        let (w, i) = (self.well(), self.arrival.0);
        let way = rooms::unit(sub(w[(i + 1) % 4], w[i]));
        way[1] * out[0] - way[0] * out[1] > 0.9
    }

    /// Drawn on the storey they start from, `on`.
    pub(super) fn draw(&self, b: &mut Build, on: &Level, bumps: &mut Vec<Solid>) {
        if let Some(rise) = self.ladder {
            return super::ladder::draw(b, self.middle(), self.x, rise, self.finish, bumps);
        }
        for r in &self.runs {
            self.flight(b, r);
            self.ramp(b.base, r, bumps);
            self.hand(b, on, r, bumps);
        }
        let Some(([x0, x1, y0, y1], z, open)) = self.landing else { return };
        let middle = (y0 + y1) * 0.5;
        let start = self.at(x0, middle);
        b.block(Skin::Finish(self.finish), start, self.x, [0.0, x1 - x0], [y0 - middle, y1 - middle], [z - WAIST, z]);
        bumps.push(wells::upright_box(start, self.x, [0.0, x1 - x0], (y1 - y0) * 0.5, [b.base + z - WAIST, b.base + z]));
        let c = [self.at(x0, y0), self.at(x1, y0), self.at(x1, y1), self.at(x0, y1)];
        for i in (0..4).filter(|&i| open[i]) {
            let (p, q) = (c[i], c[(i + 1) % 4]);
            let d = rooms::unit(sub(q, p));
            for [from, to] in on.beside(p, q, [d[1], -d[0]]) {
                wells::rail(b, bumps, self.finish, along(p, d, from), along(p, d, to), z, RAIL_IN);
            }
        }
    }

    /// The rail on the floor they come up to, `on`, around what is open. `voids`: what is cut out of
    /// the floor of that room for a mezzanine. There is one rail between the two, not one each.
    pub(super) fn guard(&self, b: &mut Build, on: &Level, voids: &[Well], bumps: &mut Vec<Solid>) {
        let w = self.well();
        if self.ladder.is_some() {
            self.bar_the_way(b.base, bumps);
        }
        for i in 0..4 {
            let (p, q) = (w[i], w[(i + 1) % 4]);
            let (d, len) = (rooms::unit(sub(q, p)), far(p, q));
            let out = [d[1], -d[0]];
            let at = |off: f64| -> Vec<Span> { voids.iter().filter_map(|v| wells::over(v, along(p, out, off), d, len)).collect() };
            // In the hole there is no floor to fall from; the hand rail goes along the steps.
            let mut gone = at(-TOUCHING);
            let mut free = on.beside(p, q, out);
            if self.arrival.0 == i {
                free = wells::less_of(free, &[self.arrival.1]);
            }
            let strips = self.strips(voids, i, &at(TOUCHING + 0.5), &gone);
            for s in &strips {
                self.close(b, on, voids, (p, d, out), *s, bumps);
            }
            gone.extend(strips);
            for [from, to] in wells::less_of(free, &gone).into_iter().filter(|s| s[1] - s[0] > 8.0) {
                wells::rail(b, bumps, self.finish, along(p, d, from), along(p, d, to), 0.0, -RAIL_IN);
            }
        }
    }

    /// Along a side, where there is only a strip of floor before a hole.
    fn strips(&self, voids: &[Well], i: usize, touching: &[Span], within: &[Span]) -> Vec<Span> {
        let w = self.well();
        let (p, q) = (w[i], w[(i + 1) % 4]);
        let d = rooms::unit(sub(q, p));
        let out = [d[1], -d[0]];
        let band = [along(p, out, STRIP), along(q, out, STRIP), along(q, out, TOUCHING + 0.5), along(p, out, TOUCHING + 0.5)];
        let mut all: Vec<Span> = voids.iter().filter_map(|v| {
            let part = wells::within(v, &band);
            let at = part.iter().map(|q| rooms::cross(out, sub(*q, p)));
            let s = at.fold([f64::MAX, f64::MIN], |s, t| [s[0].min(t), s[1].max(t)]);
            (part.len() > 2 && s[1] - s[0] > 1.0).then_some(s)
        }).collect();
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut one: Vec<Span> = Vec::new();
        for s in all {
            match one.last_mut() {
                Some(l) if s[0] - l[1] < 1.0 => l[1] = l[1].max(s[1]),
                _ => one.push(s),
            }
        }
        // Where one comes out there is no strip.
        let out_of = if self.arrival.0 == i { vec![self.arrival.1] } else { Vec::new() };
        let one = [touching, within, &out_of].into_iter().fold(one, |all, gone| wells::less_of(all, gone));
        one.into_iter().filter(|s| s[1] - s[0] > 10.0).collect()
    }

    /// Both ends of a strip, so that nobody goes in between the stairs and the hole.
    fn close(&self, b: &mut Build, on: &Level, voids: &[Well], (p, d, out): (P2, P2, P2), [from, to]: Span, bumps: &mut Vec<Solid>) {
        for (t, side) in [(from, -1.0), (to, 1.0)] {
            let deep = voids.iter().filter_map(|v| wells::over(v, along(p, d, t - side), out, STRIP * 2.0)).map(|s| s[0]).fold(f64::MAX, f64::min);
            if !(2.0..=STRIP * 2.0).contains(&deep) {
                continue;
            }
            let line = along(p, d, t + side * RAIL_IN);
            let before = along(along(line, out, deep * 0.5), d, side * 16.0);
            let open = voids.iter().map(|v| &v[..]).chain([&self.well()[..]]).any(|w| crate::hollow::holds(w, before));
            if on.is_free(before) && !open {
                wells::rail(b, bumps, self.finish, line, along(line, out, deep), 0.0, 0.0);
            }
        }
    }

    fn flight(&self, b: &mut Build, r: &Run) {
        let skin = Skin::Finish(self.finish);
        let (half, l, s) = (self.wide * 0.5, left(r.d), skin.scale());
        let p = |t: f64, o: f64| along(along(r.at, r.d, t), l, o);
        let slope = self.riser / STEP;
        let under = |t: f64| (r.from + t * slope - WAIST).max(0.0);
        // Where the underside leaves the floor.
        let lifts = ((WAIST - r.from) / slope).max(0.0);
        for i in 0..r.steps {
            let (t0, t1) = (i as f64 * STEP, (i + 1) as f64 * STEP);
            let (low, top) = (r.from + i as f64 * self.riser, r.from + (i + 1) as f64 * self.riser);
            b.upright(skin, p(t0, -half), p(t0, half), [low, top], [-r.d[0], -r.d[1]], 0.0);
            b.level(skin, &[p(t0, -half), p(t1, -half), p(t1, half), p(t0, half)], top, true);
            // From the corner no other is in line with, or the fan would leave some out.
            let mut side = vec![[t1, under(t1)], [t1, top], [t0, top], [t0, low], [t0, under(t0)]];
            if lifts > t0 + 0.1 && lifts < t1 - 0.1 {
                side.push([lifts, 0.0]);
            }
            for (o, out) in [(half, l), (-half, [-l[0], -l[1]])] {
                let face: Vec<P3> = side.iter().map(|q| up(p(q[0], o), q[1])).collect();
                b.flat(skin, &face, up(out, 0.0), |q| [((q[0] - r.at[0]) * r.d[0] + (q[1] - r.at[1]) * r.d[1]) * s, -q[2] * s]);
                side[1..].reverse();
            }
        }
        let (run, top) = (r.steps as f64 * STEP, r.from + r.steps as f64 * self.riser);
        let z = |t: f64| r.from + t * slope - WAIST;
        slanted(b, skin, r, [lifts, run], [-half, half], [z(lifts), z(run)], false);
        if r.more > 0.1 {
            b.block(skin, r.at, r.d, [run, run + r.more], [-half, half], [top - WAIST, top]);
        } else if r.last {
            b.upright(skin, p(run, -half), p(run, half), [top - WAIST, top], r.d, 0.0);
        }
    }

    /// What one walks on: half a step before the first one to half a step before the end.
    fn ramp(&self, base: f64, r: &Run, bumps: &mut Vec<Solid>) {
        let run = r.steps as f64 * STEP;
        let top = r.from + r.steps as f64 * self.riser;
        let half = self.wide * 0.5;
        bumps.push(self.along_run(base, r, [-STEP * 0.5, run - STEP * 0.5], 0.0, half, [-WAIST * 0.5, WAIST * 0.5]));
        bumps.push(wells::upright_box(r.at, r.d, [run - STEP * 0.5, run + r.more], half, [base + top - WAIST, base + top]));
    }

    /// A box that goes up with the steps, between two places along them; `o` to their left, `z` its
    /// middle and half its height, square to the slope from what one walks on.
    fn along_run(&self, base: f64, r: &Run, t: [f64; 2], o: f64, half: f64, z: [f64; 2]) -> Solid {
        let tilt = self.riser.atan2(STEP);
        let (sin, cos) = tilt.sin_cos();
        let middle = (t[0] + t[1]) * 0.5;
        let on = along(along(r.at, r.d, middle - sin * z[0]), left(r.d), o);
        let height = base + r.from + (middle / STEP + 0.5) * self.riser + cos * z[0];
        Solid {
            centre: up(on, height).map(|v| (v * 0.01) as f32),
            half: [(t[1] - t[0]) * 0.5 / cos, half, z[1]].map(|v| (v * 0.01) as f32),
            turn: r.d[1].atan2(r.d[0]) as f32,
            tilt: tilt as f32,
        }
    }

    fn hand(&self, b: &mut Build, on: &Level, r: &Run, bumps: &mut Vec<Solid>) {
        let (half, l) = (self.wide * 0.5, left(r.d));
        let run = r.steps as f64 * STEP;
        // Over the front of each step.
        let front = |t: f64| r.from + (t / STEP + 1.0) * self.riser;
        for (side, out) in [(1.0, l), (-1.0, [-l[0], -l[1]])] {
            let (first, o) = (along(r.at, out, half), side * (half - RAIL_IN));
            for [from, to] in on.beside(first, along(first, r.d, run), out) {
                let z = |t: f64| front(t) + HAND;
                let (wood, around) = (Skin::Finish(self.finish), [o - 3.0, o + 3.0]);
                slanted(b, wood, r, [from, to], around, [z(from) + 5.0, z(to) + 5.0], true);
                slanted(b, wood, r, [from, to], around, [z(from), z(to)], false);
                let p = |t: f64, o: f64| along(along(r.at, r.d, t), l, o);
                let s = wood.scale();
                for (o, n) in [(around[1], l), (around[0], [-l[0], -l[1]])] {
                    let face = [up(p(from, o), z(from)), up(p(to, o), z(to)), up(p(to, o), z(to) + 5.0), up(p(from, o), z(from) + 5.0)];
                    b.flat(wood, &face, up(n, 0.0), |q| [((q[0] - r.at[0]) * r.d[0] + (q[1] - r.at[1]) * r.d[1]) * s, -q[2] * s]);
                }
                for (t, n) in [(from, [-r.d[0], -r.d[1]]), (to, r.d)] {
                    b.upright(wood, p(t, around[0]), p(t, around[1]), [z(t), z(t) + 5.0], n, 0.0);
                }
                // One post every other step, and one on the last.
                let steps = (0..r.steps).filter(|i| i % 2 == 0 || i + 1 == r.steps);
                for (i, t) in steps.map(|i| (i, (i as f64 + 0.5) * STEP)).filter(|(_, t)| *t > from && *t < to) {
                    let foot = r.from + (i + 1) as f64 * self.riser;
                    b.block(Skin::Finish(FRAME), r.at, r.d, [t - 1.5, t + 1.5], [o - 1.5, o + 1.5], [foot, z(t) + 1.0]);
                }
                bumps.push(self.along_run(b.base, r, [from, to], side * half, 3.0, [RAIL * 0.45, RAIL * 0.4]));
            }
        }
    }
}

/// A face that goes up along a run, from `z[0]` at `t[0]` to `z[1]` at `t[1]`, seen from above or
/// from below.
fn slanted(b: &mut Build, skin: Skin, r: &Run, t: [f64; 2], o: [f64; 2], z: [f64; 2], above: bool) {
    if t[1] - t[0] < 0.1 {
        return;
    }
    let (l, s) = (left(r.d), skin.scale());
    let p = |i: usize, o: f64| up(along(along(r.at, r.d, t[i]), l, o), z[i]);
    let (run, rise) = (t[1] - t[0], z[1] - z[0]);
    let long = run.hypot(rise);
    let sign = if above { 1.0 / long } else { -1.0 / long };
    let normal = [-r.d[0] * rise * sign, -r.d[1] * rise * sign, run * sign];
    b.flat(skin, &[p(0, o[0]), p(1, o[0]), p(1, o[1]), p(0, o[1])], normal, |q| {
        let v = [q[0] - r.at[0], q[1] - r.at[1]];
        [(v[0] * l[0] + v[1] * l[1]) * s, (v[0] * r.d[0] + v[1] * r.d[1]) * s * long / run]
    });
}
