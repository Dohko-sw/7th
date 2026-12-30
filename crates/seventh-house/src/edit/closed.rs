//! The closed rooms walls make. The editor's own finder, for what it needs of them while a wall is
//! pulled; the shape's (`crate::rooms`) says the same of a plan that is kept.

use std::collections::BTreeMap;

use super::geo::{self, P, p};
use crate::plan::Wall;

#[derive(Debug, Clone, PartialEq)]
pub struct Closed {
    /// Turning left; a wall that ends inside is gone along both ways.
    pub outline: Vec<[i32; 2]>,
    /// What stands inside without touching the outline.
    pub holes: Vec<Vec<[i32; 2]>>,
    /// The walls around it, and whether it is their left side that looks in.
    pub sides: Vec<(usize, bool)>,
    /// In square centimetres.
    pub area: f64,
}

impl Closed {
    pub fn has(&self, q: P) -> bool {
        geo::inside(&self.outline, q) && !self.holes.iter().any(|h| geo::inside(h, q))
    }

    /// A point inside it, far from its walls.
    pub fn middle(&self) -> [i32; 2] {
        const CUTS: i32 = 16;
        let span = |i: usize| {
            let v = self.outline.iter().map(|c| c[i]);
            (v.clone().min().unwrap_or(0) as f64, v.max().unwrap_or(0) as f64)
        };
        let ((x0, x1), (y0, y1)) = (span(0), span(1));
        let lines = || std::iter::once(&self.outline).chain(&self.holes).flat_map(|l| (0..l.len()).map(move |i| (l[i], l[(i + 1) % l.len()])));
        let mut best = (-1.0, p(self.outline[0]));
        for i in 1..CUTS {
            for j in 1..CUTS {
                let part = |a: f64, b: f64, n: i32| a + (b - a) * n as f64 / CUTS as f64;
                let q = p(geo::whole([part(x0, x1, i), part(y0, y1, j)]));
                if self.has(q) {
                    let room = lines().map(|(a, b)| geo::away(p(a), p(b), q)).fold(f64::MAX, f64::min);
                    // The first of those as far, so that a square's is its middle.
                    let centre = geo::far(q, [(x0 + x1) * 0.5, (y0 + y1) * 0.5]) * 1e-3;
                    if room - centre > best.0 {
                        best = (room - centre, q);
                    }
                }
            }
        }
        geo::whole(best.1)
    }
}

pub fn closed(walls: &[Wall]) -> Vec<Closed> {
    // Each wall is gone along both ways: 2i from a to b, 2i+1 back.
    let from = |e: usize| if e % 2 == 0 { walls[e / 2].a } else { walls[e / 2].b };
    let to = |e: usize| from(e ^ 1);
    let mut nodes: BTreeMap<[i32; 2], Vec<usize>> = BTreeMap::new();
    for e in 0..walls.len() * 2 {
        nodes.entry(from(e)).or_default().push(e);
    }
    let angle = |e: usize| {
        let d = geo::sub(p(to(e)), p(from(e)));
        d[1].atan2(d[0])
    };
    for out in nodes.values_mut() {
        out.sort_by(|&a, &b| angle(a).total_cmp(&angle(b)));
    }
    // Which walls hang together.
    let mut part: Vec<usize> = (0..walls.len()).collect();
    for out in nodes.values() {
        for w in out.windows(2) {
            let (a, b) = (part[w[0] / 2], part[w[1] / 2]);
            if a != b {
                part.iter_mut().filter(|p| **p == b).for_each(|p| *p = a);
            }
        }
    }
    // Always the next to the right: what is left of the way is one face.
    let next = |e: usize| {
        let out = &nodes[&to(e)];
        let at = out.iter().position(|&o| o == e ^ 1).unwrap_or(0);
        out[(at + out.len() - 1) % out.len()]
    };
    let mut seen = vec![false; walls.len() * 2];
    let (mut rooms, mut backs) = (Vec::new(), Vec::new());
    for start in 0..seen.len() {
        if seen[start] {
            continue;
        }
        let (mut e, mut way) = (start, Vec::new());
        while !seen[e] {
            seen[e] = true;
            way.push(e);
            e = next(e);
        }
        let outline: Vec<_> = way.iter().map(|&e| from(e)).collect();
        let sides = way.iter().map(|&e| (e / 2, e % 2 == 0)).collect();
        let area = geo::area(&outline);
        let one = (part[start / 2], Closed { outline, holes: Vec::new(), sides, area });
        if area > 1.0 { rooms.push(one) } else { backs.push(one) }
    }
    for (of, back) in backs {
        let q = p(back.outline[0]);
        let around = rooms.iter_mut().filter(|(r, c)| *r != of && geo::inside(&c.outline, q));
        if let Some((_, c)) = around.min_by(|a, b| a.1.area.total_cmp(&b.1.area)) {
            c.area += back.area;
            c.sides.extend(back.sides);
            c.holes.push(back.outline);
        }
    }
    rooms.into_iter().map(|(_, c)| c).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(a: [i32; 2], b: [i32; 2]) -> Wall {
        Wall { a, b, thick: 15, left: 0, right: 0, ..Default::default() }
    }

    fn ring(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<Wall> {
        let c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        (0..4).map(|i| wall(c[i], c[(i + 1) % 4])).collect()
    }

    #[test]
    fn a_square_is_one_room_and_a_wall_across_makes_two() {
        let mut w = ring(-400, -400, 400, 400);
        let one = closed(&w);
        assert_eq!((one.len(), one[0].area, one[0].middle()), (1, 640_000.0, [0, 0]));
        assert!(one[0].sides.iter().all(|s| s.1), "drawn turning left: their left looks in");
        // The top and the bottom are cut where it meets them.
        w[0].b = [0, -400];
        w[2].b = [0, 400];
        w.extend([wall([0, -400], [400, -400]), wall([0, 400], [-400, 400]), wall([0, -400], [0, 400])]);
        assert_eq!(closed(&w).iter().map(|c| c.area).collect::<Vec<_>>(), [320_000.0; 2]);
    }

    #[test]
    fn what_stands_inside_is_a_hole_and_a_wall_that_ends_is_not_a_room() {
        let mut w = ring(-400, -400, 400, 400);
        w.extend(ring(-100, -100, 100, 100));
        w.push(wall([400, 400], [600, 600]));
        w.push(wall([200, 200], [300, 200]));
        let c = closed(&w);
        assert_eq!(c.len(), 2);
        let (big, small) = if c[0].area > c[1].area { (&c[0], &c[1]) } else { (&c[1], &c[0]) };
        assert_eq!((big.area, small.area, big.holes.len()), (600_000.0, 40_000.0, 2));
        assert!(big.has([200.0, 0.0]) && !big.has([0.0, 0.0]) && small.has([0.0, 0.0]) && !big.has([500.0, 0.0]));
        assert!(big.has(p(big.middle())));
        assert_eq!(big.sides.iter().filter(|s| s.0 == 9).count(), 2, "both sides of a wall standing in it are its own");
    }
}
