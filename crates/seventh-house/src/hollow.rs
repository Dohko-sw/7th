//! Outlines cut in a ceiling, or in an upper floor for it to be a mezzanine, or that part a floor in
//! several finishes. Their corners can be round, and they can go in: they are given as pieces
//! without hollows to who draws them.

use serde::{Deserialize, Serialize};

use crate::plan::REACH;

type P2 = [f64; 2];

pub const CORNERS: std::ops::RangeInclusive<usize> = 3..=16;
/// The widest corner: more than any outline takes.
pub const ROUNDEST: i32 = 1_500;
/// How far over a ceiling one goes, or under it.
pub const RISES: std::ops::RangeInclusive<i32> = -150..=200;
/// What there must be under a ceiling that comes down.
pub const HEADROOM: i32 = 200;
/// The smallest, in square centimetres, and its shortest side.
const SMALLEST: f64 = 1_600.0;
const SHORTEST: f64 = 10.0;
/// A round corner turns by no more than this from a side to the next, in degrees.
const BEND: f64 = 15.0;

/// How far from stairs a mezzanine's edge has the same rail as they do.
const BESIDE: f64 = 50.0;

/// What an outline is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    /// The ceiling, higher or lower there.
    Ceiling,
    /// No floor there: what is left of it is a mezzanine.
    Void,
    /// Another finish of the floor. The last one drawn goes over the others.
    Zone,
}

impl Layer {
    pub const ALL: [Layer; 3] = [Layer::Void, Layer::Ceiling, Layer::Zone];
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hollow {
    /// Turning to the left.
    pub points: Vec<[i32; 2]>,
    /// How round each corner is: its radius. Those that are missing are not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub round: Vec<i32>,
    /// Of a ceiling: how far over it, under it below 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub up: i32,
    /// Of a ceiling or of a part of a floor, that of its room without; of a void, its rail's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<u8>,
    /// How much that finish is turned to the left, in degrees.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: i32,
}

pub(crate) fn is_zero(v: &i32) -> bool {
    *v == 0
}

fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Above 0 when `c` is to the left of the way from `a` to `b`.
fn turns(a: P2, b: P2, c: P2) -> f64 {
    cross(sub(b, a), sub(c, a))
}

fn along(a: P2, d: P2, t: f64) -> P2 {
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

pub(crate) fn area(p: &[P2]) -> f64 {
    (0..p.len()).map(|i| cross(p[i], p[(i + 1) % p.len()])).sum::<f64>() * 0.5
}

impl Hollow {
    pub fn round_of(&self, corner: usize) -> i32 {
        self.round.get(corner).copied().unwrap_or(0)
    }

    /// The same radii, one for each corner; none when none is round.
    pub fn set_round(&mut self, corner: Option<usize>, to: i32) {
        let mut all: Vec<i32> = (0..self.points.len()).map(|i| self.round_of(i)).collect();
        for (_, r) in all.iter_mut().enumerate().filter(|(i, _)| corner.is_none_or(|c| c == *i)) {
            *r = to.clamp(0, ROUNDEST);
        }
        self.round = if all.iter().any(|r| *r > 0) { all } else { Vec::new() };
    }

    /// Another corner after this one.
    pub fn add(&mut self, after: usize, at: [i32; 2]) {
        let mut all: Vec<i32> = (0..self.points.len()).map(|i| self.round_of(i)).collect();
        all.insert(after + 1, 0);
        self.points.insert(after + 1, at);
        self.round = if all.iter().any(|r| *r > 0) { all } else { Vec::new() };
    }

    pub fn remove(&mut self, corner: usize) {
        if corner < self.points.len() {
            self.points.remove(corner);
            if corner < self.round.len() {
                self.round.remove(corner);
            }
        }
    }

    /// As it is drawn, its round corners in short sides. A radius goes no further than the middle
    /// of the sides it is between.
    pub fn outline(&self) -> Vec<P2> {
        let n = self.points.len();
        let p: Vec<P2> = self.points.iter().map(|q| q.map(f64::from)).collect();
        let mut out: Vec<P2> = Vec::with_capacity(n);
        for i in 0..n {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let [(u, l0), (v, l1)] = [a, c].map(|q| {
                let (d, l) = (sub(q, b), sub(q, b)[0].hypot(sub(q, b)[1]).max(1e-9));
                ([d[0] / l, d[1] / l], l)
            });
            let r = f64::from(self.round_of(i));
            let bend = cross([-u[0], -u[1]], v).atan2(-(u[0] * v[0] + u[1] * v[1]));
            if r < 1.0 || l0 < 1.0 || l1 < 1.0 || bend.abs() < 0.05 || bend.abs() > 3.0 {
                out.push(b);
                continue;
            }
            let half = (bend.abs() * 0.5).tan();
            let reach = (r * half).min(l0 * 0.5).min(l1 * 0.5);
            let r = reach / half;
            let (from, side) = (along(b, u, reach), bend.signum());
            // From the first side, the middle of the circle is where it turns to.
            let d = [-u[0], -u[1]];
            let middle = along(from, [-d[1] * side, d[0] * side], r);
            let steps = (bend.abs().to_degrees() / BEND).ceil().max(1.0) as usize;
            for k in 0..=steps {
                if k == steps {
                    out.push(along(b, v, reach));
                    break;
                }
                let (s, c) = (bend * k as f64 / steps as f64).sin_cos();
                let q = sub(from, middle);
                out.push([middle[0] + q[0] * c - q[1] * s, middle[1] + q[0] * s + q[1] * c]);
            }
        }
        let same = |a: P2, b: P2| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.05;
        out.dedup_by(|a, b| same(*a, *b));
        while out.len() > 1 && same(out[0], out[out.len() - 1]) {
            out.pop();
        }
        out
    }

    /// The same in pieces without hollows, that share their corners.
    pub fn pieces(&self) -> Vec<Vec<P2>> {
        pieces(&self.outline())
    }

    /// A point well in it.
    pub fn inside(&self) -> P2 {
        let all = self.pieces();
        let best = all.iter().max_by(|a, b| area(a).total_cmp(&area(b)));
        best.map_or([0.0; 2], |p| [0, 1].map(|k| p.iter().map(|q| q[k]).sum::<f64>() / p.len() as f64))
    }

    /// The finish of a void's rail: the one it was given, else that of the stairs it is beside, so
    /// that both are one rail. `stairs`: the hole each comes up through, and its finish.
    pub fn rail(&self, stairs: &[([P2; 4], u8)]) -> Option<u8> {
        let ring = self.outline();
        let near = |w: &[P2; 4]| holds(&ring, w[0]) || apart(&ring, w).min(apart(w, &ring)) <= BESIDE;
        self.finish.or_else(|| stairs.iter().find(|(w, _)| near(w)).map(|s| s.1))
    }

    /// In square centimetres.
    pub fn area(&self) -> f64 {
        area(&self.outline())
    }

    /// Why its outline cannot be.
    pub fn check(&self) -> Result<(), &'static str> {
        if !CORNERS.contains(&self.points.len()) || self.round.len() > self.points.len() {
            return Err("une découpe a trop ou pas assez de coins");
        }
        if self.points.iter().flatten().any(|c| c.abs() > REACH) || self.round.iter().any(|r| !(0..=ROUNDEST).contains(r)) {
            return Err("une découpe est hors du logement");
        }
        let p: Vec<P2> = self.points.iter().map(|q| q.map(f64::from)).collect();
        let n = p.len();
        if (0..n).any(|i| sub(p[(i + 1) % n], p[i]).iter().fold(0.0f64, |l, v| l.hypot(*v)) < SHORTEST) {
            return Err("deux coins sont trop près l'un de l'autre");
        }
        let drawn = self.outline();
        if !is_simple(&p) || !is_simple(&drawn) {
            return Err("les côtés d'une découpe se croisent");
        }
        if area(&drawn) < SMALLEST {
            return Err("cette découpe est trop petite");
        }
        Ok(())
    }
}

/// From the corners of an outline to the nearest side of another.
fn apart(corners: &[P2], other: &[P2]) -> f64 {
    let to = |q: P2, a: P2, b: P2| {
        let (d, r) = (sub(b, a), sub(q, a));
        let t = ((r[0] * d[0] + r[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0.0, 1.0);
        let off = sub(q, along(a, d, t));
        off[0].hypot(off[1])
    };
    let all = corners.iter().flat_map(|q| (0..other.len()).map(move |i| to(*q, other[i], other[(i + 1) % other.len()])));
    all.fold(f64::MAX, f64::min)
}

/// Whether no side meets another but the next one.
fn is_simple(p: &[P2]) -> bool {
    let n = p.len();
    let meets = |a: P2, b: P2, c: P2, d: P2| {
        let on = |a: P2, b: P2, q: P2| (0..2).all(|k| q[k] >= a[k].min(b[k]) - 1e-9 && q[k] <= a[k].max(b[k]) + 1e-9);
        let (s, t) = ([turns(a, b, c), turns(a, b, d)], [turns(c, d, a), turns(c, d, b)]);
        if s[0] * s[1] < 0.0 && t[0] * t[1] < 0.0 {
            return true;
        }
        s[0] == 0.0 && on(a, b, c) || s[1] == 0.0 && on(a, b, d) || t[0] == 0.0 && on(c, d, a) || t[1] == 0.0 && on(c, d, b)
    };
    (0..n).all(|i| {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        // The next side does not come back on this one.
        let back = turns(a, b, c).abs() < 1e-9 && (sub(a, b)[0] * sub(c, b)[0] + sub(a, b)[1] * sub(c, b)[1]) > 0.0;
        !back && (i + 2..n).filter(|j| (j + 1) % n != i).all(|j| !meets(a, b, p[j], p[(j + 1) % n]))
    })
}

/// An outline that turns to the left, as pieces without hollows with its own corners only.
pub(crate) fn pieces(p: &[P2]) -> Vec<Vec<P2>> {
    let n = p.len();
    let flat = 1e-6;
    if n < 3 {
        return Vec::new();
    }
    if (0..n).all(|i| turns(p[i], p[(i + 1) % n], p[(i + 2) % n]) >= -flat) {
        return vec![p.to_vec()];
    }
    // In triangles first, an ear at a time.
    let mut left: Vec<usize> = (0..n).collect();
    let mut all: Vec<Vec<usize>> = Vec::with_capacity(n);
    while left.len() > 3 {
        let m = left.len();
        let ear = |i: usize| {
            let t = [left[(i + m - 1) % m], left[i], left[(i + 1) % m]];
            let [a, b, c] = t.map(|k| p[k]);
            let clear = |q: P2| turns(a, b, q) < flat || turns(b, c, q) < flat || turns(c, a, q) < flat;
            let size = turns(a, b, c);
            (size > flat && left.iter().filter(|k| !t.contains(k)).all(|&k| clear(p[k]))).then(|| {
                // The one the least like a needle.
                let long = [sub(b, a), sub(c, b), sub(a, c)].iter().map(|d| d[0] * d[0] + d[1] * d[1]).fold(0.0, f64::max);
                (size / long, i)
            })
        };
        let best = (0..m).filter_map(ear).max_by(|a, b| a.0.total_cmp(&b.0)).map(|e| e.1);
        // Only corners in a line are left: one of them is no corner.
        let i = best.unwrap_or_else(|| {
            (0..m).min_by(|&i, &j| {
                let size = |i: usize| turns(p[left[(i + m - 1) % m]], p[left[i]], p[left[(i + 1) % m]]).abs();
                size(i).total_cmp(&size(j))
            }).unwrap_or(0)
        });
        if best.is_some() {
            all.push(vec![left[(i + m - 1) % m], left[i], left[(i + 1) % m]]);
        }
        left.remove(i);
    }
    all.push(left);
    // Then two by two, as long as the whole has no hollow.
    let mut i = 0;
    while i < all.len() {
        let joined = (i + 1..all.len()).find_map(|j| join(p, &all[i], &all[j]).map(|new| (j, new)));
        match joined {
            Some((j, new)) => {
                all.swap_remove(j);
                all[i] = new;
            }
            None => i += 1,
        }
    }
    all.into_iter().map(|one| one.into_iter().map(|k| p[k]).collect()).collect()
}

/// Two pieces with a side in common as one, when that has no hollow.
fn join(p: &[P2], a: &[usize], b: &[usize]) -> Option<Vec<usize>> {
    let (n, m) = (a.len(), b.len());
    let (i, j) = (0..n).find_map(|i| {
        let (s, e) = (a[i], a[(i + 1) % n]);
        (0..m).find(|&j| b[j] == e && b[(j + 1) % m] == s).map(|j| (i, j))
    })?;
    // From after the side round to it, then the other one from after it.
    let mut ring: Vec<usize> = (1..=n).map(|k| a[(i + k) % n]).collect();
    ring.extend((2..m).map(|k| b[(j + k) % m]));
    let r = ring.len();
    (0..r).all(|k| turns(p[ring[k]], p[ring[(k + 1) % r]], p[ring[(k + 2) % r]]) >= -1e-6).then_some(ring)
}

/// Whether a point is in an outline.
pub fn holds(outline: &[P2], q: P2) -> bool {
    let n = outline.len();
    let crosses = |i: usize| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
    };
    (0..n).filter(|i| crosses(*i)).count() % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(points: &[[i32; 2]], round: &[i32]) -> Hollow {
        Hollow { points: points.to_vec(), round: round.to_vec(), ..Hollow::default() }
    }

    const L: [[i32; 2]; 6] = [[0, 0], [400, 0], [400, 150], [150, 150], [150, 400], [0, 400]];

    #[test]
    fn a_square_as_round_as_can_be_is_a_circle() {
        let h = of(&[[0, 0], [300, 0], [300, 300], [0, 300]], &[ROUNDEST; 4]);
        h.check().unwrap();
        let out = h.outline();
        assert_eq!(out.len(), 24);
        assert!(out.iter().all(|q| ((q[0] - 150.0).hypot(q[1] - 150.0) - 150.0).abs() < 0.01), "{out:?}");
        assert_eq!(h.pieces().len(), 1);
        assert!((h.area() - std::f64::consts::PI * 22_500.0).abs() < 900.0);
    }

    #[test]
    fn a_corner_that_goes_in_is_rounded_the_other_way() {
        let h = of(&L, &[0, 0, 0, 80]);
        let out = h.outline();
        assert_eq!(out.len(), 5 + 7);
        // It is filled: there is more of it than before.
        assert!(h.area() > of(&L, &[]).area() + 1_000.0);
        let bends = (0..out.len()).filter(|&i| turns(out[i], out[(i + 1) % 12], out[(i + 2) % 12]) < -1e-6).count();
        assert_eq!(bends, 7);
    }

    #[test]
    fn pieces_have_no_hollow_share_their_corners_and_cover_all_of_it() {
        let star: Vec<[i32; 2]> = (0..16).map(|i| {
            let (r, a) = (if i % 2 == 0 { 400.0 } else { 150.0 }, f64::from(i) * std::f64::consts::PI / 8.0);
            [(r * a.cos()) as i32, (r * a.sin()) as i32]
        }).collect();
        for (points, round) in [(&L[..], vec![]), (&L[..], vec![60; 6]), (&star[..], vec![]), (&star[..], vec![30; 16]), (&L[..], vec![1_500; 6])] {
            let h = of(points, &round);
            h.check().unwrap();
            let (out, all) = (h.outline(), h.pieces());
            let sum: f64 = all.iter().map(|p| area(p)).sum();
            assert!((sum - h.area()).abs() < 1e-3, "{sum} of {}", h.area());
            for p in &all {
                let n = p.len();
                assert!((0..n).all(|i| turns(p[i], p[(i + 1) % n], p[(i + 2) % n]) >= -1e-6));
                assert!(p.iter().all(|q| out.contains(q)));
            }
            assert!(all.len() < out.len(), "{} pieces of {}", all.len(), out.len());
            assert!(holds(&out, h.inside()));
        }
    }

    #[test]
    fn what_crosses_itself_or_is_nothing_is_refused() {
        for bad in [
            of(&[[0, 0], [300, 300], [300, 0], [0, 300]], &[]),
            of(&[[0, 0], [300, 0], [300, 300], [150, -50]], &[]),
            of(&[[0, 0], [300, 0], [100, 0], [100, 200]], &[]),
            of(&[[0, 0], [0, 300], [300, 300], [300, 0]], &[]),
            of(&[[0, 0], [20, 0], [20, 20], [0, 20]], &[]),
            of(&[[0, 0], [300, 0], [300, 4], [0, 300]], &[]),
            of(&[[0, 0], [300, 0]], &[]),
            of(&[[0, 0], [90_000, 0], [0, 300]], &[]),
            of(&L, &[-1]),
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
        of(&L, &[]).check().unwrap();
    }

    #[test]
    fn corners_come_and_go_with_their_radius() {
        let mut h = of(&L, &[]);
        h.set_round(Some(2), 40);
        h.add(0, [200, -50]);
        assert_eq!((h.points.len(), h.round.clone()), (7, vec![0, 0, 0, 40, 0, 0, 0]));
        h.remove(3);
        h.set_round(None, 0);
        assert!(h.round.is_empty() && h.points.len() == 6);
    }
}
