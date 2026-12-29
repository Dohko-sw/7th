//! Where what is in hand comes to be: on corners, walls and the grid, against walls, in walls.

use super::body::Body;
use super::closed::Closed;
use super::geo::{self, P, p};
use super::graph::{Why, ends};
use crate::plan::{Opening, Plan, Wall};

pub const OUT: Why = "hors des pièces";
pub const MANY_STASHES: Why = "trop de points de stockage : 20 au plus";
pub const FULL_WALL: Why = "pas assez de place sur ce mur";

/// Openings keep this from a wall's ends when they can: another wall's thickness is there.
const EDGE: f64 = 10.0;
/// How near a wall an object goes against it.
const AGAINST: f64 = 30.0;

/// The point meant near `q`: a corner, a wall, else on the grid. `near`: how far those pull.
/// The second is whether it is a corner or a wall.
pub fn point(plan: &Plan, q: P, grid: i32, near: f64) -> (P, bool) {
    let corners = plan.walls.iter().flat_map(|w| [p(w.a), p(w.b)]);
    let corner = corners.map(|c| (geo::far(c, q), c)).filter(|c| c.0 <= near).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, c)) = corner {
        return (c, true);
    }
    let g = [geo::snap(q[0], grid), geo::snap(q[1], grid)];
    let on = plan.walls.iter().filter_map(|w| {
        let (a, b) = ends(w);
        let (s, off) = geo::along(a, b, q);
        let u = geo::unit(geo::sub(b, a));
        (s > 0.0 && s < geo::far(a, b) && off.abs() <= near).then(|| {
            // On the grid along the wall.
            let s = geo::along(a, b, g).0.clamp(0.0, geo::far(a, b));
            (off.abs(), geo::add(a, geo::mul(u, s)))
        })
    });
    match on.min_by(|a, b| a.0.total_cmp(&b.0)) {
        Some((_, q)) => (p(geo::whole(q)), true),
        None => (g, false),
    }
}

/// How what is drawn is helped to its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// On the grid, or on a line that means something near by.
    Soft,
    /// Along the plan's own two ways only.
    Straight,
    Free,
}

/// The slants a wall falls into by itself.
const SLANT: f64 = 15.0;

/// The end of walls that go to each of `from`: a corner or a wall it comes on, a slant by steps of
/// 15 degrees, in line with a wall or level with a corner, else on the grid.
pub fn end(plan: &Plan, from: &[P], q: P, grid: i32, near: f64, aim: Aim) -> P {
    let (at, caught) = point(plan, q, grid, near);
    let corner = plan.walls.iter().any(|w| p(w.a) == at || p(w.b) == at);
    match (aim, from) {
        (Aim::Straight, [from]) => straight(plan, *from, q, at, grid, near),
        (Aim::Free, _) => p(geo::whole(at)),
        _ if corner => at,
        _ if caught => {
            // Where a slant comes on that wall.
            let on = plan.walls.iter().filter(|w| geo::away(p(w.a), p(w.b), at) < 1.0);
            let meets = on.flat_map(|w| from.iter().filter_map(|o| geo::meet(*o, slant(*o, q), p(w.a), geo::sub(p(w.b), p(w.a))).filter(|x| geo::away(p(w.a), p(w.b), *x) < 0.5)));
            let best = meets.filter(|x| geo::far(*x, q) <= near).min_by(|a, b| geo::far(*a, q).total_cmp(&geo::far(*b, q)));
            p(geo::whole(best.unwrap_or(at)))
        }
        _ => p(geo::whole(lines(plan, from, q, at, grid, near * 0.5))),
    }
}

/// The nearest of the slants from `from` to `q`.
fn slant(from: P, q: P) -> P {
    let d = geo::sub(q, from);
    geo::turned([1.0, 0.0], (d[1].atan2(d[0]).to_degrees() / SLANT).round() * SLANT)
}

/// `q` on one of the lines within `pull` of it, or where two of them cross; else `at`, of the grid,
/// when that is nearer.
fn lines(plan: &Plan, from: &[P], q: P, at: P, grid: i32, pull: f64) -> P {
    let mut all: Vec<(P, P)> = Vec::new();
    for &o in from {
        all.push((o, slant(o, q)));
        for w in &plan.walls {
            let (a, b) = ends(w);
            if a == o || b == o {
                all.push((o, geo::unit(geo::sub(b, a))));
            }
        }
    }
    for c in plan.walls.iter().flat_map(|w| [p(w.a), p(w.b)]) {
        all.extend([(c, [1.0, 0.0]), (c, [0.0, 1.0])]);
    }
    let off = |l: &(P, P)| geo::cross(l.1, geo::sub(q, l.0)).abs();
    all.retain(|l| off(l) <= pull);
    let mut best = (geo::far(at, q), at);
    let mut offer = |cost: f64, x: P| {
        if cost < best.0 {
            best = (cost, x);
        }
    };
    for (i, l) in all.iter().enumerate() {
        let x = geo::add(l.0, geo::mul(l.1, step(l.1, geo::dot(geo::sub(q, l.0), l.1), grid)));
        // Being on it matters more than the grid, and how far along less than both.
        offer(off(l) * 0.5 + geo::far(x, q) * 0.1, x);
        for m in &all[i + 1..] {
            if let Some(x) = geo::meet(l.0, l.1, m.0, m.1).filter(|x| geo::far(*x, q) <= pull) {
                offer(geo::far(x, q) * 0.5, x);
            }
        }
    }
    best.1
}

/// So far along a way, by steps of the grid; those of a slant that never comes on it are short.
fn step(way: P, long: f64, grid: i32) -> f64 {
    let (x, y) = (way[0].abs(), way[1].abs());
    if (x - y).abs() < 1e-6 {
        geo::snap(long * x, grid) / x
    } else if x < 1e-6 || y < 1e-6 {
        geo::snap(long, grid)
    } else {
        geo::snap(long, grid.min(10))
    }
}

fn straight(plan: &Plan, from: P, q: P, at: P, grid: i32, near: f64) -> P {
    let raw = geo::sub(q, from);
    let way = if raw[0].abs() >= raw[1].abs() { [raw[0].signum(), 0.0] } else { [0.0, raw[1].signum()] };
    // Up to a wall it comes on, or level with a corner.
    let walls = plan.walls.iter().filter_map(|w| {
        let (a, b) = ends(w);
        geo::meet(from, way, a, geo::sub(b, a)).filter(|x| geo::away(a, b, *x) < 0.5)
    });
    let level = plan.walls.iter().flat_map(|w| [p(w.a), p(w.b)]).map(|c| geo::add(from, geo::mul(way, geo::dot(geo::sub(c, from), way))));
    let long = geo::dot(raw, way);
    let good = |x: &P| (geo::dot(geo::sub(*x, from), way) - long).abs() <= near && geo::dot(geo::sub(*x, from), way) > 0.0;
    let nearest = |a: &P, b: &P| geo::far(*a, q).total_cmp(&geo::far(*b, q));
    let to = walls.filter(good).min_by(nearest).or_else(|| level.filter(good).min_by(nearest));
    // The grid's own line, when it starts on it.
    let on_grid = geo::add(from, geo::mul(way, geo::dot(geo::sub(at, from), way)));
    let start = geo::dot(from, way);
    let to = to.unwrap_or(if grid > 1 && (geo::snap(start, grid) - start).abs() < 0.5 { on_grid } else { geo::add(from, geo::mul(way, geo::snap(long, grid))) });
    p(geo::whole(to))
}

/// The rectangle of a wall on the floor.
pub fn foot(w: &Wall) -> [P; 4] {
    let (a, b) = ends(w);
    let off = geo::mul(geo::left(geo::unit(geo::sub(b, a))), w.thick as f64 * 0.5);
    [geo::sub(a, off), geo::sub(b, off), geo::add(b, off), geo::add(a, off)]
}

/// The nearest place to `at` for an opening so wide on a wall, beside those there (but `without`).
pub fn slot(plan: &Plan, wall: usize, at: f64, wide: i32, without: Option<usize>) -> Option<i32> {
    let w = plan.walls.get(wall)?;
    let (length, half) = (w.length() as f64, wide as f64 * 0.5);
    let others: Vec<&Opening> = plan.openings.iter().enumerate().filter(|(i, o)| o.wall == wall && Some(*i) != without).map(|(_, o)| o).collect();
    for edge in [EDGE, 0.0] {
        let (least, most) = ((half + edge).ceil(), (length - half - edge).floor());
        if least > most {
            continue;
        }
        let beside = others.iter().flat_map(|o| {
            let gap = ((o.wide + wide) as f64 * 0.5).ceil();
            [o.at as f64 - gap, o.at as f64 + gap]
        });
        let free = |s: &f64| *s >= least && *s <= most && others.iter().all(|o| (s - o.at as f64).abs() * 2.0 >= (o.wide + wide) as f64);
        let best = std::iter::once(at.round().clamp(least, most)).chain(beside).filter(free);
        if let Some(s) = best.min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())) {
            return Some(s as i32);
        }
    }
    None
}

/// The way into the room from a side of a wall.
pub fn inward(w: &Wall, left: bool) -> P {
    let (a, b) = ends(w);
    geo::mul(geo::left(geo::unit(geo::sub(b, a))), if left { 1.0 } else { -1.0 })
}

/// The turn of an object whose back is against a wall one looks from along `inward`.
pub fn back_to(inward: P) -> f64 {
    geo::round_turn(inward[0].atan2(-inward[1]).to_degrees())
}

/// The faces of a room's walls the middle of a body is in front of, the nearest first: how far,
/// which wall and side.
fn faces(plan: &Plan, room: &Closed, body: &Body) -> Vec<(f64, usize, bool)> {
    let at = body.middle();
    let mut near: Vec<(f64, usize, bool)> = Vec::new();
    for &(i, left) in &room.sides {
        let w = &plan.walls[i];
        let (a, b) = ends(w);
        let n = inward(w, left);
        let reach = body.half_along(geo::left(n));
        let s = geo::along(a, b, at).0;
        let off = geo::dot(geo::sub(at, a), n) - w.thick as f64 * 0.5;
        if s > -reach && s < geo::far(a, b) + reach && off > -w.thick as f64 {
            near.push((off, i, left));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near
}

/// Out of the walls it is in, and against `first` when it is near that one.
fn beside(plan: &Plan, room: &Closed, mut body: Body, first: Option<usize>) -> Body {
    // More than once: against one wall it may come into another.
    for _ in 0..3 {
        for (_, i, left) in faces(plan, room, &body) {
            let w = &plan.walls[i];
            let n = inward(w, left);
            // As it turned: what is kept clear is the room it takes, not a box drawn along the wall.
            let gap = geo::dot(geo::sub(body.middle(), p(w.a)), n) - w.thick as f64 * 0.5 - body.half_along(n);
            if gap < 0.0 || (gap < AGAINST && first == Some(i)) {
                body.at = geo::sub(body.at, geo::mul(n, gap));
            }
        }
    }
    body
}

/// How near another object one goes against it: less for what is small, a chair goes under a table.
fn pull(body: &Body) -> f64 {
    let half = |i: usize| (body.size.max[i] - body.size.min[i]) as f64 * 0.5;
    (half(0).min(half(1)) * 0.5).clamp(4.0, 25.0)
}

/// Where the middle of a body goes when it is against others turned as it is, and level with them.
/// `q`: the point meant for it. Along what it goes against, it stays where it is unless its sides
/// or its middle come near the other's.
fn against(body: &Body, q: P, others: &[Body]) -> Option<P> {
    let near = pull(body);
    let square = |o: &Body| {
        let off = (o.turn - body.turn).rem_euclid(90.0);
        off.min(90.0 - off) < 0.5
    };
    // A carpet is under the others, not beside them.
    let level = |o: &Body| body.bottom().max(o.bottom()) + 5.0 < body.top().min(o.top());
    let others: Vec<&Body> = others.iter().filter(|o| square(o) && level(o)).collect();
    // How far from `at` it is against one, along `u`, and whether it is beside it at all.
    let touch = |o: &Body, u: P, at: P| {
        let v = geo::left(u);
        let d = geo::sub(at, o.middle());
        let (along, aside) = (geo::dot(d, u), geo::dot(d, v));
        let full = body.half_along(u) + o.half_along(u);
        let beside = aside.abs() < body.half_along(v) + o.half_along(v) - 1.0;
        beside.then(|| if along < 0.0 { -full - along } else { full - along })
    };
    let least = |a: &f64, b: &f64| a.abs().total_cmp(&b.abs());
    let ways = |o: &Body| {
        let u = geo::turned([1.0, 0.0], o.turn);
        [u, geo::left(u)]
    };
    let all = others.iter().flat_map(|o| ways(o).map(|u| (*o, u))).filter_map(|(o, u)| touch(o, u, q).map(|by| (by, u, o)));
    let (by, u, o) = all.filter(|c| c.0.abs() <= near).min_by(|a, b| least(&a.0, &b.0))?;
    let v = geo::left(u);
    let along = geo::dot(q, u) + by;
    let at = geo::add(geo::mul(u, along), geo::mul(v, geo::dot(q, v)));
    // Level with it by its middle or a side, or against another one in the corner they make.
    let (mine, its) = (body.half_along(v), o.half_along(v));
    let off = geo::dot(geo::sub(o.middle(), at), v);
    let levels = [off, off + its - mine, off - its + mine].into_iter();
    let corner = others.iter().filter_map(|c| touch(c, v, at));
    let aside = levels.chain(corner).filter(|d| d.abs() <= near).min_by(least).map_or(geo::dot(body.middle(), v), |d| geo::dot(q, v) + d);
    Some(geo::add(geo::mul(u, along), geo::mul(v, aside)))
}

/// Moved just out of the walls it is in.
pub fn clear(plan: &Plan, room: &Closed, body: Body) -> Body {
    beside(plan, room, body, None)
}

/// An object on the floor of a room, its middle around `q`: against the wall near it, its back to
/// it when `turns`, never into one, and against the `others` near it.
pub fn stand(plan: &Plan, room: &Closed, mut body: Body, q: P, grid: i32, turns: bool, others: &[Body]) -> Body {
    body.put(q);
    let first = faces(plan, room, &body).into_iter().next().filter(|&(off, i, left)| {
        let deep = if turns { (body.size.max[1] - body.size.min[1]) as f64 * 0.5 } else { body.half_along(inward(&plan.walls[i], left)) };
        off < deep + AGAINST
    });
    if let (true, Some((_, i, left))) = (turns, first) {
        body.turn = back_to(inward(&plan.walls[i], left)).round();
    }
    body.put([geo::snap(q[0], grid), geo::snap(q[1], grid)]);
    let first = first.map(|f| f.1);
    body = beside(plan, room, body, first);
    if let Some(middle) = against(&body, q, others) {
        body.put(middle);
        body = beside(plan, room, body, first);
    }
    body
}

/// Degrees on steps of 15, or as they are.
pub fn turn(degrees: f64, free: bool) -> i32 {
    let t = if free { degrees.round() } else { (degrees / 15.0).round() * 15.0 };
    geo::round_turn(t).round() as i32
}
