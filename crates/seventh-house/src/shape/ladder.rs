//! A ladder: two rails that lean, its rungs, and one box that leans with them. Nobody walks up it:
//! the client takes the body along ([`crate::ladder`]).

use super::*;
use super::stairs::Laid;
use crate::ladder::{FOOT, GRIP, RUNG, TOP, WIDE};

/// Of a rail: as wide as it is seen from before, and as deep.
const RAIL_WIDE: f64 = 5.0;
const RAIL_DEEP: f64 = 8.0;
const ROD: f64 = 3.6;

/// A bar between two points: `x` is to its side, and level.
fn bar(b: &mut Build, skin: Skin, from: P3, to: P3, x: P3, wide: f64, deep: f64) {
    let d = less(to, from);
    let long = dot(d, d).sqrt();
    let d = d.map(|v| v / long);
    let y = cross(d, x);
    let s = skin.scale();
    let p = |t: f64, i: f64, j: f64| -> P3 { std::array::from_fn(|k| from[k] + d[k] * t + x[k] * i * wide * 0.5 + y[k] * j * deep * 0.5) };
    for (n, i) in [(x, [(1.0, -1.0), (1.0, 1.0)]), (x.map(|v| -v), [(-1.0, -1.0), (-1.0, 1.0)]), (y, [(-1.0, 1.0), (1.0, 1.0)]), (y.map(|v| -v), [(-1.0, -1.0), (1.0, -1.0)])] {
        let [a, c] = i;
        let side = if n == x || n == x.map(|v| -v) { y } else { x };
        let face = [p(0.0, a.0, a.1), p(long, a.0, a.1), p(long, c.0, c.1), p(0.0, c.0, c.1)];
        b.flat(skin, &face, n, |q| {
            let r = less(q, from);
            [dot(r, d) * s, dot(r, side) * s]
        });
    }
    for (t, n) in [(0.0, d.map(|v| -v)), (long, d)] {
        b.flat(skin, &[p(t, -1.0, -1.0), p(t, 1.0, -1.0), p(t, 1.0, 1.0), p(t, -1.0, 1.0)], n, |q| {
            let r = less(q, from);
            [dot(r, x) * s, dot(r, y) * s]
        });
    }
}

/// `middle`: of what it takes of the floor; `x` to its right, `rise` to the floor above.
pub(super) fn draw(b: &mut Build, middle: P2, x: P2, rise: f64, finish: u8, bumps: &mut Vec<Solid>) {
    let (skin, ahead, side) = (Skin::Finish(finish), left(x), up(x, 0.0));
    let lean = (TOP - FOOT) / rise;
    let p = |o: f64, z: f64| up(along(along(middle, x, o), ahead, FOOT + lean * z), z);
    let out = (WIDE - RAIL_WIDE) * 0.5;
    for o in [-out, out] {
        bar(b, skin, p(o, 0.0), p(o, rise + GRIP), side, RAIL_WIDE, RAIL_DEEP);
    }
    let n = (rise / RUNG).round().max(1.0);
    for i in 1..n as usize {
        let z = i as f64 * rise / n;
        let (from, to) = (p(-out, z), p(out, z));
        // Its length goes to the right, and its side is level too.
        bar(b, skin, from, to, up([-ahead[0], -ahead[1]], 0.0), ROD, ROD);
    }
    let long = rise.hypot(TOP - FOOT);
    let m = p(0.0, rise * 0.5);
    bumps.push(Solid {
        centre: [m[0], m[1], m[2] + b.base].map(|v| (v * 0.01) as f32),
        half: [long * 0.5, WIDE * 0.5, RAIL_DEEP * 0.5].map(|v| (v * 0.01) as f32),
        turn: ahead[1].atan2(ahead[0]) as f32,
        tilt: rise.atan2(TOP - FOOT) as f32,
    });
}

impl Laid {
    /// Where one steps off a ladder there is no rail to see, and nobody falls by walking there: one
    /// goes down with a key.
    pub(super) fn bar_the_way(&self, base: f64, bumps: &mut Vec<Solid>) {
        let (w, (side, [from, to])) = (self.well(), self.arrival);
        let (p, d) = (w[side], rooms::unit(sub(w[(side + 1) % 4], w[side])));
        let line = along(p, [d[1], -d[0]], wells::RAIL_IN);
        bumps.push(wells::upright_box(line, d, [from, to], 3.0, [base, base + wells::RAIL]));
    }
}
