//! The holes stairs come up through: cut out of a floor and of the ceiling under it, their edges,
//! the rail around them, and the slab one stands on, as boxes that leave them open.

use super::*;
use crate::hollow::Hollow;
use crate::plan::SLAB;

/// A hole without hollows, turning to the left. That of stairs goes from the corner at their south
/// west before they are turned.
pub(super) type Well = Vec<P2>;

/// How far out of a slanted or round hole the boxes around it can leave the floor open.
const OPEN: f64 = 12.0;
/// The narrowest of its strips.
const NARROW: f64 = 3.0;
/// Someone stands no nearer to a wall than this, to its middle.
const NEAR: f64 = 20.0;
pub(super) const RAIL: f64 = 100.0;
/// From the edge to the middle of a rail.
pub(super) const RAIL_IN: f64 = 4.0;
const POSTS: f64 = 110.0;

fn area(p: &[P2]) -> f64 {
    rooms::twice_area(p) * 0.5
}

/// What of an outline is to the left of a line, or to its right.
fn beside_line(p: &[P2], a: P2, b: P2, to_left: bool) -> Vec<P2> {
    let (d, sign) = (rooms::unit(sub(b, a)), if to_left { 1.0 } else { -1.0 });
    let flat: Vec<P3> = p.iter().map(|p| up(*p, 0.0)).collect();
    cut_off(&flat, |q| sign * rooms::cross(d, sub([q[0], q[1]], a))).iter().map(|q| [q[0], q[1]]).collect()
}

/// What of an outline without hollows is over a well.
pub(super) fn within(p: &[P2], w: &[P2]) -> Vec<P2> {
    (0..w.len()).fold(p.to_vec(), |p, i| beside_line(&p, w[i], w[(i + 1) % w.len()], true))
}

fn meets(p: &[P2], w: &[P2]) -> bool {
    area(&within(p, w)).abs() > 1.0
}

/// An outline without hollows less the wells, in outlines without hollows.
fn without(p: &[P2], wells: &[Well]) -> Vec<Vec<P2>> {
    let mut left = vec![p.to_vec()];
    for w in wells {
        left = left.into_iter().flat_map(|mut p| {
            if !meets(&p, w) {
                return vec![p];
            }
            let mut out = Vec::new();
            for i in 0..w.len() {
                let (a, b) = (w[i], w[(i + 1) % w.len()]);
                out.push(beside_line(&p, a, b, false));
                p = beside_line(&p, a, b, true);
            }
            out.retain(|p| area(p).abs() > 0.5);
            out
        }).collect();
    }
    left
}

/// A level face less the wells. The pieces share all their corners: no light comes between two.
pub(super) fn cover(b: &mut Build, skin: Skin, outlines: &[&[P2]], wells: &[Well], z: f64, above: bool) {
    if !outlines.iter().any(|p| wells.iter().any(|w| meets(p, w))) {
        return outlines.iter().for_each(|p| b.level(skin, p, z, above));
    }
    let pieces: Vec<Vec<P2>> = outlines.iter().flat_map(|p| without(p, wells)).collect();
    let corners: Vec<P2> = pieces.iter().flatten().copied().collect();
    for p in &pieces {
        let n = p.len() as f64;
        let middle = [0, 1].map(|k| p.iter().map(|q| q[k]).sum::<f64>() / n);
        for i in 0..p.len() {
            let (a, c) = (p[i], p[(i + 1) % p.len()]);
            let (d, len) = (rooms::unit(sub(c, a)), far(a, c));
            let mut on: Vec<(f64, P2)> = vec![(0.0, a), (len, c)];
            on.extend(corners.iter().filter_map(|&q| {
                let r = sub(q, a);
                let t = r[0] * d[0] + r[1] * d[1];
                (t > 0.05 && t < len - 0.05 && rooms::cross(d, r).abs() < 0.02).then_some((t, q))
            }));
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            on.dedup_by(|x, y| x.0 - y.0 < 0.05);
            for s in on.windows(2) {
                b.level(skin, &[middle, s[0].1, s[1].1], z, above);
            }
        }
    }
}

/// The slab's edge all around a well, seen from in it. Heights are from the floor it is in.
pub(super) fn edges(b: &mut Build, w: &[P2]) {
    for i in 0..w.len() {
        let (p, q) = (w[i], w[(i + 1) % w.len()]);
        b.upright(Skin::Finish(FRAME), p, q, [-f64::from(SLAB), 0.0], left(rooms::unit(sub(q, p))), 0.0);
    }
}

impl Level {
    /// Where along a line someone could stand beside it, to the side `out`.
    pub(super) fn beside(&self, a: P2, b: P2, out: P2) -> Vec<[f64; 2]> {
        let (d, len) = (rooms::unit(sub(b, a)), far(a, b));
        let n = (len / 10.0).ceil().max(1.0);
        let mut all: Vec<[f64; 2]> = Vec::new();
        for i in 0..n as usize {
            let (from, to) = (i as f64 * len / n, (i + 1) as f64 * len / n);
            if !self.is_free(along(along(a, d, (from + to) * 0.5), out, NEAR)) {
                continue;
            }
            match all.last_mut() {
                Some(s) if from - s[1] < 1e-6 => s[1] = to,
                _ => all.push([from, to]),
            }
        }
        all.retain(|s| s[1] - s[0] > NEAR);
        all
    }

    /// In a room, and not in a wall but where one goes through it.
    fn is_free(&self, q: P2) -> bool {
        let g = &self.rooms.graph;
        if self.rooms.all.is_empty() {
            return true;
        }
        let in_wall = |(e, edge): (usize, &rooms::Edge)| {
            let (d, r) = (g.heading(e * 2), sub(q, g.nodes[edge.a]));
            let t = r[0] * d[0] + r[1] * d[1];
            let through = |c: &Cut| self.inner[e] && c.from < t && t < c.to && c.sill < 50.0 && self.plan.openings[c.opening].kind != Hole::Window;
            (0.0..=g.length(e * 2)).contains(&t) && rooms::cross(d, r).abs() <= edge.half + 1.0 && !self.cuts[e].iter().any(through)
        };
        self.rooms.find(q).is_some() && !g.edges.iter().enumerate().any(in_wall)
    }
}

/// A rail along a line, on a floor at `z`; `out` is where its middle is from the line, to the left.
pub(super) fn rail(b: &mut Build, bumps: &mut Vec<Solid>, finish: u8, p: P2, q: P2, z: f64, out: f64) {
    let (d, len) = (rooms::unit(sub(q, p)), far(p, q));
    let frame = Skin::Finish(FRAME);
    let mut block = |skin, t: [f64; 2], wide: f64, low: f64, high: f64| b.block(skin, p, d, t, [out - wide, out + wide], [z + low, z + high]);
    block(Skin::Finish(finish), [0.0, len], 3.0, RAIL - 5.0, RAIL);
    for low in [25.0, 48.0, 71.0] {
        block(frame, [2.0, len - 2.0], 0.9, low, low + 1.8);
    }
    let gaps = ((len - 4.0) / POSTS).ceil().max(1.0);
    for i in 0..=gaps as usize {
        let t = i as f64 * (len - 4.0) / gaps;
        block(frame, [t, t + 4.0], 2.0, 0.0, RAIL - 5.0);
    }
    let base = b.base;
    bumps.push(upright_box(p, d, [0.0, len], 3.0, [base + z, base + z + RAIL]));
}

/// A box along a line, turned around z only.
pub(super) fn upright_box(at: P2, d: P2, t: [f64; 2], half: f64, z: [f64; 2]) -> Solid {
    let m = along(at, d, (t[0] + t[1]) * 0.5);
    Solid {
        centre: up(m, (z[0] + z[1]) * 0.5).map(|v| (v * 0.01) as f32),
        half: [(t[1] - t[0]) * 0.5, half, (z[1] - z[0]) * 0.5].map(|v| (v * 0.01) as f32),
        turn: d[1].atan2(d[0]) as f32,
        tilt: 0.0,
    }
}

/// From one x to another, then from one y to another.
type Rect = [f64; 4];

/// A slab between two heights as boxes, over all of a rectangle but the wells: the way most of them
/// lie is exact, another leaves a little more open than it is.
pub(super) fn slab(low: P2, high: P2, z: [f64; 2], wells: &[Well]) -> Vec<Solid> {
    let turn = wells.first().map_or(0.0, |w| {
        let d = sub(w[1], w[0]);
        let quarter = std::f64::consts::FRAC_PI_2;
        let a = d[1].atan2(d[0]);
        a - (a / quarter).round() * quarter
    });
    let (sin, cos) = turn.sin_cos();
    let x = [cos, sin];
    let into = |p: P2| [p[0] * cos + p[1] * sin, p[1] * cos - p[0] * sin];
    let around = |p: &[P2]| -> Rect {
        let end = |k: usize, f: fn(f64, f64) -> f64| p.iter().map(|p| p[k]).reduce(f).unwrap_or(0.0);
        [end(0, f64::min), end(0, f64::max), end(1, f64::min), end(1, f64::max)]
    };
    let mut all = vec![around(&[low, [high[0], low[1]], high, [low[0], high[1]]].map(into))];
    for w in wells {
        let w: Vec<P2> = w.iter().map(|p| into(*p)).collect();
        let straight = w.len() == 4 && (0..4).all(|i| sub(w[(i + 1) % 4], w[i]).iter().any(|v| v.abs() < 0.5));
        let bounds = around(&w);
        all = all.into_iter().flat_map(|r| {
            if straight {
                return take(r, bounds);
            }
            let (from, to) = (bounds[0].max(r[0]), bounds[1].min(r[1]));
            if from >= to || bounds[2] >= r[3] || bounds[3] <= r[2] {
                return vec![r];
            }
            let mut out = vec![[r[0], from, r[2], r[3]], [to, r[1], r[2], r[3]]];
            let mut strips: Vec<Rect> = Vec::new();
            stripped(&w, from, to, &mut strips);
            out.extend(strips.into_iter().flat_map(|h| take([h[0], h[1], r[2], r[3]], h)));
            out
        }).filter(|r| r[1] - r[0] > 0.5 && r[3] - r[2] > 0.5).collect();
    }
    all.into_iter().map(|r| {
        let m = [(r[0] + r[1]) * 0.5, (r[2] + r[3]) * 0.5];
        Solid {
            centre: [m[0] * cos - m[1] * sin, m[0] * sin + m[1] * cos, (z[0] + z[1]) * 0.5].map(|v| (v * 0.01) as f32),
            half: [r[1] - r[0], r[3] - r[2], z[1] - z[0]].map(|v| (v * 0.005) as f32),
            turn: x[1].atan2(x[0]) as f32,
            tilt: 0.0,
        }
    }).collect()
}

/// From where to where an outline goes at an `x` it is at.
fn chord(w: &[P2], x: f64) -> P2 {
    let mut of = [f64::MAX, f64::MIN];
    for i in 0..w.len() {
        let (a, b) = (w[i], w[(i + 1) % w.len()]);
        if x < a[0].min(b[0]) - 1e-9 || x > a[0].max(b[0]) + 1e-9 {
            continue;
        }
        let at = |t: f64| a[1] + (b[1] - a[1]) * t.clamp(0.0, 1.0);
        let along = b[0] - a[0];
        for y in if along.abs() < 1e-9 { [a[1], b[1]] } else { [at((x - a[0]) / along); 2] } {
            of = [of[0].min(y), of[1].max(y)];
        }
    }
    if of[0] > of[1] { [w[0][1]; 2] } else { of }
}

/// An outline without hollows as rectangles, the narrower the steeper it goes: no further out of it
/// than [`OPEN`], but where it ends in a point.
fn stripped(w: &[P2], from: f64, to: f64, out: &mut Vec<Rect>) {
    let (a, b) = (chord(w, from), chord(w, to));
    let within = w.iter().filter(|p| p[0] > from && p[0] < to).map(|p| p[1]);
    let hole = within.fold([a[0].min(b[0]), a[1].max(b[1])], |h, y| [h[0].min(y), h[1].max(y)]);
    let least = [a[0].max(b[0]), a[1].min(b[1])];
    if to - from > NARROW && (least[0] - hole[0] > OPEN || hole[1] - least[1] > OPEN) {
        let half = (from + to) * 0.5;
        stripped(w, from, half, out);
        return stripped(w, half, to, out);
    }
    // As far as it is as deep, it is one.
    match out.last_mut() {
        Some(s) if (s[2] - hole[0]).abs() < 0.01 && (s[3] - hole[1]).abs() < 0.01 => s[1] = to,
        _ => out.push([from, to, hole[0], hole[1]]),
    }
}

/// A rectangle less another.
fn take(r: Rect, h: Rect) -> Vec<Rect> {
    if h[0] >= r[1] || h[1] <= r[0] || h[2] >= r[3] || h[3] <= r[2] {
        return vec![r];
    }
    let (x0, x1) = (h[0].max(r[0]), h[1].min(r[1]));
    vec![[r[0], x0, r[2], r[3]], [x1, r[1], r[2], r[3]], [x0, x1, r[2], h[2]], [x0, x1, h[3], r[3]]]
}

/// What is cut in a floor for a mezzanine: its edge, seen from in it, and a rail where one could
/// fall from.
pub(super) fn void(b: &mut Build, on: &Level, h: &Hollow, bumps: &mut Vec<Solid>) {
    let ring = h.outline();
    let n = ring.len();
    edges(b, &ring);
    let way = |i: usize| rooms::unit(sub(ring[(i + 1) % n], ring[i % n]));
    // Out of it, the rail's sides are longer than the edge's where it turns.
    let more = |i: usize| {
        let (d, e) = (way(i + n - 1), way(i));
        RAIL_IN * (rooms::cross(d, e).atan2(d[0] * e[0] + d[1] * e[1]) * 0.5).tan()
    };
    for i in 0..n {
        let (p, q) = (ring[i], ring[(i + 1) % n]);
        let (d, len) = (way(i), far(p, q));
        let out = [d[1], -d[0]];
        // The short sides of a round corner are all there or not.
        let free = if len > 2.0 * NEAR { on.beside(p, q, out) } else if on.is_free(along(along(p, d, len * 0.5), out, NEAR)) { vec![[0.0, len]] } else { Vec::new() };
        for [from, to] in free {
            let from = if from < 0.1 { -more(i) } else { from };
            let to = if to > len - 0.1 { len + more((i + 1) % n) } else { to };
            if to - from > 5.0 {
                rail(b, bumps, h.finish.unwrap_or(FRAME), along(p, d, from), along(p, d, to), 0.0, -RAIL_IN);
            }
        }
    }
}

/// Where a ceiling goes up or comes down: its sides, and what is level there. The corners are those
/// of the hole left in the ceiling around it.
pub(super) fn recess(b: &mut Build, h: &Hollow, finish: u8, z: f64) {
    let (ring, skin, up) = (h.outline(), Skin::Finish(h.finish.unwrap_or(finish)), f64::from(h.up));
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        let l = left(rooms::unit(sub(q, p)));
        // Seen from in it when it goes up, from around it when it comes down.
        let (heights, normal) = if up > 0.0 { ([z, z + up], l) } else { ([z + up, z], [-l[0], -l[1]]) };
        b.upright(skin, p, q, heights, normal, 0.0);
    }
    for p in h.pieces() {
        for i in 1..p.len() - 1 {
            b.level(skin, &[p[0], p[i], p[i + 1]], z + up, false);
        }
    }
}
