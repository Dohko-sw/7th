//! The walls of a plan as a graph, and the rooms they close. Walls that cross, end on another one
//! or lie over it are cut where they meet, so that nothing after this has to think of it. Lengths
//! are centimetres, as in the plan.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::plan::{Coat, Opening, Plan};

pub type P2 = [f64; 2];

/// Points this near are one.
const SAME: f64 = 1.5;
/// Two lines are the same way under this sine.
const PARALLEL: f64 = 0.03;
/// What is left of an opening narrower than this is wall.
const NARROW: f64 = 5.0;

/// A stretch of wall between two nodes with nothing meeting it in between.
#[derive(Debug, Clone)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    /// Half its thickness.
    pub half: f64,
    pub left: Coat,
    pub right: Coat,
    /// The wall it comes from, and where on it the edge starts: same way.
    pub wall: usize,
    pub from: f64,
    pub cuts: Vec<Cut>,
}

/// The part of an opening that is in an edge, along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    pub opening: usize,
    pub from: f64,
    pub to: f64,
    pub sill: f64,
    pub top: f64,
}

/// Half an edge: the edge gone along from one of its ends. `edge * 2`, plus 1 from `b`.
pub type Way = usize;

#[derive(Debug, Clone, Default)]
pub struct Graph {
    pub nodes: Vec<P2>,
    pub edges: Vec<Edge>,
    /// The edges of each wall and whether each goes the other way.
    pub of_wall: Vec<Vec<(usize, bool)>>,
    /// The ends of each wall once pulled to what they touch.
    pub ends: Vec<[P2; 2]>,
    /// Which way each edge goes, and how far.
    go: Vec<(P2, f64)>,
}

pub(crate) fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

pub(crate) fn along(a: P2, d: P2, t: f64) -> P2 {
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

fn dot(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(crate) fn cross(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub(crate) fn far(a: P2, b: P2) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

pub(crate) fn unit(v: P2) -> P2 {
    let l = dot(v, v).sqrt().max(1e-9);
    [v[0] / l, v[1] / l]
}

/// To the left of a way.
pub(crate) fn left(d: P2) -> P2 {
    [-d[1], d[0]]
}

/// Twice the area, positive when it turns to the left.
pub(crate) fn twice_area(p: &[P2]) -> f64 {
    (0..p.len()).map(|i| cross(p[i], p[(i + 1) % p.len()])).sum()
}

pub(crate) fn holds(poly: &[P2], p: P2) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

/// Keys of ours, a few thousand of them: a hash that resists nobody and costs nothing.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }

    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(u64::from(*b)));
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(23) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }

    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
}

type Table<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

/// The nodes, found again by where they are.
#[derive(Default)]
struct Nodes {
    at: Vec<P2>,
    cells: Table<(i64, i64), Vec<usize>>,
}

impl Nodes {
    fn get(&mut self, p: P2) -> usize {
        let cell = |v: f64| (v / 4.0).floor() as i64;
        let (x, y) = (cell(p[0]), cell(p[1]));
        for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                if let Some(n) = self.cells.get(&(i, j)).and_then(|c| c.iter().find(|&&n| far(self.at[n], p) <= SAME)) {
                    return *n;
                }
            }
        }
        self.at.push(p);
        self.cells.entry((x, y)).or_default().push(self.at.len() - 1);
        self.at.len() - 1
    }
}

impl Graph {
    pub fn of(plan: &Plan) -> Graph {
        let f = |p: [i32; 2]| [f64::from(p[0]), f64::from(p[1])];
        let drawn: Vec<[P2; 2]> = plan.walls.iter().map(|w| [f(w.a), f(w.b)]).collect();
        let half: Vec<f64> = plan.walls.iter().map(|w| f64::from(w.thick) * 0.5).collect();
        let n = drawn.len();

        // An end drawn on the side of a wall belongs on its middle line.
        let mut ends = drawn.clone();
        for i in 0..n {
            for e in 0..2 {
                let p = drawn[i][e];
                if (0..n).any(|j| j != i && drawn[j].iter().any(|q| far(*q, p) <= SAME)) {
                    continue;
                }
                let own = unit(sub(drawn[i][1], drawn[i][0]));
                let mut best: Option<(f64, P2)> = None;
                for j in (0..n).filter(|&j| j != i) {
                    let [a, b] = drawn[j];
                    let (d, len) = (unit(sub(b, a)), far(a, b));
                    let t = dot(sub(p, a), d);
                    let off = cross(d, sub(p, a));
                    if t < -SAME || t > len + SAME || off.abs() > half[j] + SAME {
                        continue;
                    }
                    let sine = cross(own, d);
                    let mut to = along(a, d, t.clamp(0.0, len));
                    if sine.abs() > 0.3 {
                        // On along its own way: it keeps its direction.
                        let on = along(p, own, cross(sub(a, p), d) / sine);
                        if (0.0..=len).contains(&dot(sub(on, a), d)) {
                            to = on;
                        }
                    }
                    if best.is_none_or(|b| off.abs() < b.0) {
                        best = Some((off.abs(), to));
                    }
                }
                if let Some((_, to)) = best.filter(|(_, to)| far(*to, drawn[i][1 - e]) > SAME * 2.0) {
                    ends[i][e] = to;
                }
            }
        }

        // Where each wall is cut.
        let mut nodes = Nodes::default();
        let mut on: Vec<Vec<usize>> = ends.iter().map(|e| e.map(|p| nodes.get(p)).to_vec()).collect();
        for i in 0..n {
            for j in i + 1..n {
                let ([a, b], [c, d]) = (ends[i], ends[j]);
                let (u, v) = (unit(sub(b, a)), unit(sub(d, c)));
                let (lu, lv) = (far(a, b), far(c, d));
                let mut touched = false;
                for (k, q, o, w, l) in [(i, c, a, u, lu), (i, d, a, u, lu), (j, a, c, v, lv), (j, b, c, v, lv)] {
                    let t = dot(sub(q, o), w);
                    if t > -SAME && t < l + SAME && cross(w, sub(q, o)).abs() <= SAME {
                        on[k].push(nodes.get(q));
                        touched = true;
                    }
                }
                let sine = cross(u, v);
                if touched || sine.abs() < PARALLEL {
                    continue;
                }
                let (t, s) = (cross(sub(c, a), v) / sine, cross(sub(c, a), u) / sine);
                if (0.0..=lu).contains(&t) && (0.0..=lv).contains(&s) {
                    let x = nodes.get(along(a, u, t));
                    on[i].push(x);
                    on[j].push(x);
                }
            }
        }

        let nodes = nodes.at;
        let mut known: Table<(usize, usize), usize> = Table::default();
        let mut g = Graph { nodes, edges: Vec::new(), of_wall: vec![Vec::new(); n], ends, go: Vec::new() };
        for (i, mut cuts) in on.into_iter().enumerate() {
            let [a, b] = g.ends[i];
            let d = unit(sub(b, a));
            let place = |k: usize| dot(sub(g.nodes[k], a), d);
            cuts.sort_by(|x, y| place(*x).total_cmp(&place(*y)));
            cuts.dedup();
            for k in cuts.windows(2) {
                let (from, w) = (place(k[0]), &plan.walls[i]);
                if k[0] == k[1] {
                    continue;
                }
                let key = (k[0].min(k[1]), k[0].max(k[1]));
                let e = *known.entry(key).or_insert_with(|| {
                    g.edges.push(Edge { a: k[0], b: k[1], half: half[i], left: w.coat(true), right: w.coat(false), wall: i, from, cuts: Vec::new() });
                    g.edges.len() - 1
                });
                g.of_wall[i].push((e, g.edges[e].a != k[0]));
            }
        }
        let go = |e: &Edge| (unit(sub(g.nodes[e.b], g.nodes[e.a])), far(g.nodes[e.a], g.nodes[e.b]));
        g.go = g.edges.iter().map(go).collect();
        for (k, o) in plan.openings.iter().enumerate() {
            g.open(plan, k, o);
        }
        g
    }

    fn open(&mut self, plan: &Plan, opening: usize, o: &Opening) {
        let Some(w) = plan.walls.get(o.wall) else { return };
        // The end may have been pulled: the opening stays where it was drawn.
        let [a, b] = self.ends[o.wall];
        let first = [f64::from(w.a[0]), f64::from(w.a[1])];
        let d = unit(sub(b, a));
        let middle = f64::from(o.at) + dot(sub(first, a), d);
        let (from, to) = (middle - f64::from(o.wide) * 0.5, middle + f64::from(o.wide) * 0.5);
        for (e, back) in self.of_wall[o.wall].clone() {
            let edge = &self.edges[e];
            let (start, end) = if back { (edge.b, edge.a) } else { (edge.a, edge.b) };
            let place = |n: usize| dot(sub(self.nodes[n], a), d);
            let (s, t) = (place(start), place(end));
            let (x, y) = (from.max(s) - s, to.min(t) - s);
            if y - x < NARROW {
                continue;
            }
            let (x, y) = if back { (t - s - y, t - s - x) } else { (x, y) };
            let taken = edge.cuts.iter().any(|c| c.from < y && x < c.to);
            if !taken {
                let cut = Cut { opening, from: x, to: y, sill: f64::from(o.sill), top: f64::from(o.sill + o.high) };
                self.edges[e].cuts.push(cut);
            }
        }
    }

    pub fn start(&self, w: Way) -> usize {
        let e = &self.edges[w / 2];
        if w % 2 == 0 { e.a } else { e.b }
    }

    pub fn end(&self, w: Way) -> usize {
        self.start(w ^ 1)
    }

    pub fn length(&self, w: Way) -> f64 {
        self.go[w / 2].1
    }

    pub fn heading(&self, w: Way) -> P2 {
        let d = self.go[w / 2].0;
        if w % 2 == 0 { d } else { [-d[0], -d[1]] }
    }

    /// The ways out of every node, in the order they turn to the left, of the edges `of` keeps.
    pub(crate) fn around(&self, of: impl Fn(usize) -> bool) -> Around {
        let mut out: Vec<Vec<Way>> = vec![Vec::new(); self.nodes.len()];
        for e in (0..self.edges.len()).filter(|&e| of(e)) {
            out[self.edges[e].a].push(e * 2);
            out[self.edges[e].b].push(e * 2 + 1);
        }
        let mut a = Around { next: vec![usize::MAX; self.edges.len() * 2], before: vec![usize::MAX; self.edges.len() * 2] };
        for ways in &mut out {
            // As the angle grows, without working it out.
            let turn = |w: Way| {
                let d = self.heading(w);
                let part = d[0] / (d[0].abs() + d[1].abs());
                if d[1] < 0.0 { part - 1.0 } else { 1.0 - part }
            };
            ways.sort_by(|x, y| turn(*x).total_cmp(&turn(*y)));
            for i in 0..ways.len() {
                let next = ways[(i + 1) % ways.len()];
                a.next[ways[i]] = next;
                a.before[next] = ways[i];
            }
        }
        a
    }

    /// Where the left side of a way out of a node and the right side of the next one meet.
    pub(crate) fn corner(&self, w: Way, next: Way, more: f64) -> Corner {
        let at = self.nodes[self.start(w)];
        let (d, e) = (self.heading(w), self.heading(next));
        let (a, b) = (self.edges[w / 2].half + more, self.edges[next / 2].half + more);
        let square = |cap| Corner { first: along(at, left(d), a), t: 0.0, second: along(at, left(e), -b), u: 0.0, cap };
        if w == next {
            return square(true);
        }
        let (sine, cosine) = (cross(d, e), dot(d, e));
        if sine.abs() < PARALLEL {
            let straight = cosine < 0.0;
            // Side by side the same way, one is inside the other but for the outer side.
            return if straight { square((a - b).abs() > 0.05) } else { square(sine < 0.0) };
        }
        let (t, u) = ((a * cosine + b) / sine, (a + b * cosine) / sine);
        let meets = if sine > 0.0 {
            t <= self.length(w) && u <= self.length(next)
        } else {
            t.abs().max(u.abs()) <= 2.5 * a.max(b)
        };
        if !meets {
            return square(sine < 0.0);
        }
        let p = along(along(at, left(d), a), d, t);
        Corner { first: p, t, second: p, u, cap: false }
    }
}

pub(crate) struct Around {
    /// The next way out of the same node, turning left, and the one before.
    pub next: Vec<Way>,
    pub before: Vec<Way>,
}

/// The corner between two walls: the end of the left side of the first, `t` along it, and of the
/// right side of the second, `u` along it. `cap`: a face goes from one to the other.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Corner {
    pub first: P2,
    pub t: f64,
    pub second: P2,
    pub u: f64,
    pub cap: bool,
}

/// A closed room.
#[derive(Debug, Clone)]
pub struct Room {
    /// What one sees of it: the inner sides of its walls, turning to the left.
    pub outline: Vec<[f32; 2]>,
    /// Square metres, what stands in the middle of it taken off.
    pub area: f32,
    /// The middle lines of its walls, and of what stands closed inside it (turning right).
    pub(crate) line: Vec<P2>,
    pub(crate) holes: Vec<Vec<P2>>,
    /// The corners of what is around `line`.
    around: [P2; 2],
}

impl Room {
    pub(crate) fn has(&self, p: P2) -> bool {
        let [low, high] = self.around;
        (0..2).all(|k| p[k] >= low[k] && p[k] <= high[k]) && holds(&self.line, p) && !self.holes.iter().any(|h| holds(h, p))
    }
}

/// The closed rooms of a plan and the walls they were found from.
#[derive(Debug, Clone, Default)]
pub struct Rooms {
    pub graph: Graph,
    pub all: Vec<Room>,
    /// The room to the left of each way, for the walls that close one.
    sides: Vec<Option<usize>>,
}

pub fn of(plan: &Plan) -> Rooms {
    let graph = Graph::of(plan);
    // A wall with a free end closes nothing: off, then those that hung on it.
    let mut alive = vec![true; graph.edges.len()];
    let mut ways: Vec<Vec<usize>> = vec![Vec::new(); graph.nodes.len()];
    for (i, e) in graph.edges.iter().enumerate() {
        ways[e.a].push(i);
        ways[e.b].push(i);
    }
    let mut degree: Vec<usize> = ways.iter().map(Vec::len).collect();
    let mut loose: Vec<usize> = (0..degree.len()).filter(|&n| degree[n] == 1).collect();
    while let Some(n) = loose.pop() {
        for &e in &ways[n] {
            if !alive[e] {
                continue;
            }
            alive[e] = false;
            for m in [graph.edges[e].a, graph.edges[e].b] {
                degree[m] -= 1;
                if degree[m] == 1 {
                    loose.push(m);
                }
            }
        }
    }
    let around = graph.around(|e| alive[e]);
    let mut seen = vec![false; graph.edges.len() * 2];
    let mut sides = vec![None; graph.edges.len() * 2];
    let (mut all, mut outer): (Vec<Room>, Vec<Vec<P2>>) = (Vec::new(), Vec::new());
    for first in 0..seen.len() {
        if seen[first] || !alive[first / 2] {
            continue;
        }
        let mut walk = Vec::new();
        let mut w = first;
        while !seen[w] {
            seen[w] = true;
            walk.push(w);
            w = around.before[w ^ 1];
        }
        let line: Vec<P2> = walk.iter().map(|&w| graph.nodes[graph.start(w)]).collect();
        let twice = twice_area(&line);
        if twice <= 1.0 {
            if twice < -1.0 {
                outer.push(line);
            }
            continue;
        }
        let mut outline: Vec<P2> = Vec::with_capacity(walk.len());
        for &w in &walk {
            let c = graph.corner(w, around.next[w], 0.0);
            // The way that comes in has its left side end on the second.
            for p in [c.second, c.first] {
                if outline.last().is_none_or(|l| far(*l, p) > 0.05) {
                    outline.push(p);
                }
            }
        }
        for &w in &walk {
            sides[w] = Some(all.len());
        }
        let area = (twice_area(&outline) * 0.5e-4).max(0.0) as f32;
        let outline = outline.iter().map(|p| p.map(|v| v as f32)).collect();
        let far_end = |k: usize, f: fn(f64, f64) -> f64| line.iter().map(|p| p[k]).reduce(f).unwrap_or(0.0);
        let around = [[far_end(0, f64::min), far_end(1, f64::min)], [far_end(0, f64::max), far_end(1, f64::max)]];
        all.push(Room { outline, area, line, holes: Vec::new(), around });
    }
    // What stands closed in the middle of a room is not its floor.
    for h in outer {
        let within = |r: &Room| h.iter().all(|p| !r.line.contains(p)) && holds(&r.line, h[0]);
        let room = (0..all.len()).filter(|&i| within(&all[i])).min_by(|&i, &j| all[i].area.total_cmp(&all[j].area));
        if let Some(i) = room {
            all[i].area = (all[i].area + (twice_area(&h) * 0.5e-4) as f32).max(0.0);
            all[i].holes.push(h);
        }
    }
    Rooms { graph, all, sides }
}

impl Rooms {
    /// The room a point (centimetres) is in.
    pub fn holding(&self, p: [f32; 2]) -> Option<usize> {
        self.find(p.map(f64::from))
    }

    pub(crate) fn find(&self, p: P2) -> Option<usize> {
        self.all.iter().position(|r| r.has(p))
    }

    /// The room to the left of a way.
    pub(crate) fn beside(&self, w: Way) -> Option<usize> {
        self.sides[w].or_else(|| {
            let (a, b) = (self.graph.nodes[self.graph.start(w)], self.graph.nodes[self.graph.end(w)]);
            self.sides[w ^ 1].is_none().then(|| self.find([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5])).flatten()
        })
    }
}

/// A room's floor in triangles turning to the left.
pub(crate) fn floor(room: &Room) -> Vec<[P2; 3]> {
    let mut poly = room.line.clone();
    let right = |h: &Vec<P2>| h.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let mut holes: Vec<&Vec<P2>> = room.holes.iter().collect();
    holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for h in holes {
        bridge(&mut poly, h);
    }
    ears(poly)
}

/// Joins a hole to the outline around it by a line gone along both ways.
fn bridge(poly: &mut Vec<P2>, hole: &[P2]) {
    let h = (0..hole.len()).max_by(|&i, &j| hole[i][0].total_cmp(&hole[j][0])).unwrap_or(0);
    let p = hole[h];
    let clear = |q: P2| {
        let n = poly.len();
        let crosses = |a: P2, b: P2| {
            let side = |u: P2, v: P2, w: P2| cross(sub(v, u), sub(w, u));
            side(p, q, a) * side(p, q, b) < -1e-6 && side(a, b, p) * side(a, b, q) < -1e-6
        };
        (0..n).all(|i| !crosses(poly[i], poly[(i + 1) % n]))
            && (0..hole.len()).all(|i| !crosses(hole[i], hole[(i + 1) % hole.len()]))
    };
    // The point must see the hole from inside the room, not from behind its own corner.
    let faces = |i: usize| {
        let n = poly.len();
        let (a, b, c) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
        let (to, from, on) = (sub(p, b), sub(a, b), sub(c, b));
        if cross(sub(b, a), sub(c, b)) >= 0.0 {
            cross(on, to) >= -1e-9 && cross(to, from) >= -1e-9
        } else {
            !(cross(from, to) > 1e-9 && cross(to, on) > 1e-9)
        }
    };
    let near = |&i: &usize, &j: &usize| far(poly[i], p).total_cmp(&far(poly[j], p));
    let seen = (0..poly.len()).filter(|&i| faces(i) && clear(poly[i])).min_by(near);
    let Some(i) = seen.or_else(|| (0..poly.len()).min_by(near)) else { return };
    let back = poly[i];
    let around = (0..=hole.len()).map(|k| hole[(h + k) % hole.len()]);
    let add: Vec<P2> = around.chain([back]).collect();
    poly.splice(i + 1..i + 1, add);
}

fn ears(mut p: Vec<P2>) -> Vec<[P2; 3]> {
    let mut out = Vec::with_capacity(p.len());
    let turn = |a: P2, b: P2, c: P2| cross(sub(b, a), sub(c, a));
    let mut i = 0;
    let mut tried = 0;
    while p.len() > 2 {
        let n = p.len();
        i %= n;
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let area = turn(a, b, c);
        let corner = |q: P2| q == a || q == b || q == c;
        let flat = area.abs() < 1e-6;
        let ear = flat
            || area > 0.0
                && !p.iter().any(|&q| !corner(q) && turn(a, b, q) >= -1e-9 && turn(b, c, q) >= -1e-9 && turn(c, a, q) >= -1e-9);
        if ear || tried > n {
            // `tried`: nothing is an ear, by a hair. What turns the right way goes all the same.
            if area > 1e-6 {
                out.push([a, b, c]);
            }
            p.remove(i);
            tried = 0;
            // On from the next one but one: triangles less thin than a fan's.
            i += 1;
        } else {
            i += 1;
            tried += 1;
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::plan::{Hole, Wall};

    pub(crate) fn walls(list: &[([i32; 2], [i32; 2])]) -> Plan {
        let wall = |&(a, b): &([i32; 2], [i32; 2])| Wall { a, b, thick: 20, left: 1, right: 2, ..Default::default() };
        Plan { walls: list.iter().map(wall).collect(), openings: Vec::new(), rooms: Vec::new(), ..Plan::default() }
    }

    const SQUARE: [([i32; 2], [i32; 2]); 4] =
        [([0, 0], [600, 0]), ([600, 0], [600, 400]), ([600, 400], [0, 400]), ([0, 400], [0, 0])];

    fn with(more: &[([i32; 2], [i32; 2])]) -> Rooms {
        of(&walls(&[&SQUARE[..], more].concat()))
    }

    fn covered(r: &Room) -> f64 {
        floor(r).iter().map(|t| twice_area(t) * 0.5).sum()
    }

    fn whole(r: &Room) -> f64 {
        (twice_area(&r.line) + r.holes.iter().map(|h| twice_area(h)).sum::<f64>()) * 0.5
    }

    #[test]
    fn a_square_is_one_room_seen_from_inside_its_walls() {
        let r = with(&[]);
        assert_eq!((r.all.len(), r.graph.edges.len()), (1, 4));
        assert!((r.all[0].area - 5.8 * 3.8).abs() < 1e-3, "{}", r.all[0].area);
        assert_eq!(r.all[0].outline.len(), 4);
        assert_eq!((r.holding([300.0, 200.0]), r.holding([700.0, 200.0])), (Some(0), None));
        let backwards: Vec<_> = SQUARE.iter().rev().map(|&(a, b)| (b, a)).collect();
        assert_eq!(of(&walls(&backwards)).all.len(), 1);
    }

    #[test]
    fn a_wall_across_makes_two_rooms_even_drawn_a_little_short_or_long() {
        for (from, to) in [(0, 400), (8, 393), (-6, 409), (10, 390)] {
            let r = with(&[([250, from], [250, to])]);
            assert_eq!(r.all.len(), 2, "{from} {to}");
            let sum: f32 = r.all.iter().map(|r| r.area).sum();
            assert!((sum - 5.6 * 3.8).abs() < 0.1, "{sum}");
            assert_ne!(r.holding([100.0, 100.0]), r.holding([400.0, 100.0]));
        }
        // From one side over and out of the other.
        assert_eq!(with(&[([250, -200], [250, 600])]).all.len(), 2);
        assert_eq!(with(&[([250, 0], [250, 400]), ([0, 200], [600, 200])]).all.len(), 4);
    }

    #[test]
    fn a_wall_with_a_free_end_closes_nothing() {
        let r = with(&[([250, 0], [250, 200]), ([250, 200], [350, 200]), ([900, 0], [900, 300])]);
        assert_eq!(r.all.len(), 1);
        assert!((r.all[0].area - 5.8 * 3.8).abs() < 0.01);
        let hanging = r.graph.edges.iter().position(|e| e.wall == 4).unwrap();
        assert_eq!((r.beside(hanging * 2), r.beside(hanging * 2 + 1)), (Some(0), Some(0)));
        let outside = r.graph.edges.iter().position(|e| e.wall == 6).unwrap();
        assert_eq!(r.beside(outside * 2), None);
        assert!(of(&walls(&SQUARE[..3])).all.is_empty(), "an open square");
    }

    #[test]
    fn a_room_in_the_middle_of_another_is_not_part_of_it() {
        let block = [([200, 100], [400, 100]), ([400, 100], [400, 300]), ([400, 300], [200, 300]), ([200, 300], [200, 100])];
        let r = with(&block);
        assert_eq!(r.all.len(), 2);
        let (a, b) = (r.holding([50.0, 50.0]).unwrap(), r.holding([300.0, 200.0]).unwrap());
        assert!(a != b && r.all[a].holes.len() == 1);
        for room in &r.all {
            assert!((covered(room) - whole(room)).abs() < 1.0, "{} {}", covered(room), whole(room));
        }
        // The same hung on a wall, and on a corner.
        for link in [([200, 100], [0, 100]), ([200, 100], [0, 0])] {
            let r = with(&[&block[..], &[link]].concat());
            assert_eq!(r.all.len(), 2);
            for room in &r.all {
                assert!((covered(room) - whole(room)).abs() < 1.0);
            }
        }
    }

    #[test]
    fn walls_one_over_the_other_are_one() {
        let r = with(&[([100, 0], [700, 0]), ([600, 0], [0, 0])]);
        assert_eq!(r.all.len(), 1);
        let mut pairs: Vec<_> = r.graph.edges.iter().map(|e| (e.a.min(e.b), e.a.max(e.b))).collect();
        pairs.sort();
        let n = pairs.len();
        pairs.dedup();
        assert_eq!(pairs.len(), n);
    }

    #[test]
    fn an_opening_goes_with_what_its_wall_was_cut_in() {
        let mut p = walls(&[&SQUARE[..], &[([300, 0], [300, 400])]].concat());
        p.openings = vec![Opening { wall: 0, kind: Hole::Arch, style: 0, at: 280, wide: 200, sill: 0, high: 210, ..Opening::default() }];
        p.check().unwrap();
        let g = Graph::of(&p);
        let cuts: Vec<Cut> = g.edges.iter().flat_map(|e| e.cuts.clone()).collect();
        assert_eq!(cuts.iter().map(|c| (c.from, c.to)).collect::<Vec<_>>(), [(180.0, 300.0), (0.0, 80.0)]);
    }

    #[test]
    fn a_floor_covers_its_room_whatever_its_form() {
        // A comb of 40 teeth.
        let mut p = Vec::new();
        for i in 0..40 {
            let x = i * 60;
            p.extend([[x, 0], [x + 30, 0], [x + 30, 300], [x + 60, 300]]);
        }
        p.extend([[2400, 600], [0, 600]]);
        let list: Vec<_> = (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect();
        let r = of(&walls(&list));
        assert_eq!(r.all.len(), 1);
        assert!((covered(&r.all[0]) - whole(&r.all[0])).abs() < 1.0);
        assert!((whole(&r.all[0]) - (2400.0 * 600.0 - 40.0 * 30.0 * 300.0)).abs() < 1.0);
    }
}
