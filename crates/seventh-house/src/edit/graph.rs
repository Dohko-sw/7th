//! Walls that hang together: put in, taken away, pulled. Each function changes a plan it is given
//! and says why when it cannot; the caller keeps the plan it had. Everywhere here walls meet only
//! at their ends: one that ends on another cuts it in two, two that cross make four, and where two
//! run on one another there is one.
//!
//! How walls stretch when one is pulled follows Pascal Editor's wall tools (MIT, Pascal Group
//! Inc.); see CREDITS.md.

use super::body::{self, Body, Sizes};
use super::closed::{Closed, closed};
use super::geo::{self, P, p};
use super::stairs;
use crate::hollow::Layer;
use crate::plan::{Coat, Opening, Plan, Room, SHORTEST, Wall};

pub type Why = &'static str;

/// Points nearer than this are the same one: walls that are not square to the plan have their
/// corners on whole centimetres.
const SAME: f64 = 1.5;
/// The least between the faces of two walls side by side.
const APART: f64 = 5.0;

pub const CROSSED: Why = "deux murs se croisent";
pub const TIGHT: Why = "trop près d'un autre mur";
pub const SHARP: Why = "cet angle serait trop fermé";
pub const SHORT: Why = "ce mur serait trop court";
pub const IN_THE_WAY: Why = "une porte ou une fenêtre est sur le passage";
pub const NO_ROOM: Why = "la porte ou la fenêtre n'aurait plus la place";
pub const LOST: Why = "une pièce disparaîtrait";
/// The oak floor a room has before one is chosen.
pub const BARE_FLOOR: u8 = 18;

pub fn ends(w: &Wall) -> (P, P) {
    (p(w.a), p(w.b))
}

/// Where the middle of an opening is.
pub fn spot(plan: &Plan, o: &Opening) -> Option<P> {
    let (a, b) = ends(plan.walls.get(o.wall)?);
    Some(geo::add(a, geo::mul(geo::unit(geo::sub(b, a)), o.at as f64)))
}

/// `at` brought to where an opening so wide is inside a wall so long.
pub fn fit(at: f64, wide: i32, length: f64) -> Option<i32> {
    let half = wide as f64 * 0.5;
    let (least, most) = (half.ceil(), (length + 0.4 - half).floor());
    (least <= most).then(|| at.round().clamp(least, most) as i32)
}

/// A corner a hair away is that corner.
fn weld(plan: &Plan, q: [i32; 2]) -> [i32; 2] {
    let near = plan.walls.iter().flat_map(|w| [w.a, w.b]).filter(|n| geo::far(p(*n), p(q)) <= SAME);
    near.min_by(|a, b| geo::far(p(*a), p(q)).total_cmp(&geo::far(p(*b), p(q)))).unwrap_or(q)
}

/// Whether `q` is on the wall, clear of its ends.
fn on(a: P, b: P, q: P) -> bool {
    let (s, off) = geo::along(a, b, q);
    off.abs() <= SAME && s > SAME && s < geo::far(a, b) - SAME
}

/// Where two walls cross, clear of the ends of both.
pub fn crossing(a: P, b: P, c: P, d: P) -> Option<P> {
    let x = geo::meet(a, geo::sub(b, a), c, geo::sub(d, c))?;
    let clear = |a: P, b: P| {
        let s = geo::along(a, b, x).0;
        s > SAME && s < geo::far(a, b) - SAME
    };
    let apart = |a: P, b: P, c: P, d: P| geo::along(a, b, c).1 * geo::along(a, b, d).1 < 0.0;
    (clear(a, b) && clear(c, d) && apart(a, b, c, d) && apart(c, d, a, b)).then_some(x)
}

/// Cuts a wall in two; the half from `a` keeps its place in the list.
fn split(plan: &mut Plan, i: usize, at: [i32; 2]) -> Result<(), Why> {
    let w = plan.walls[i];
    let cut = geo::far(p(w.a), p(at));
    let (first, second) = (Wall { b: at, ..w }, Wall { a: at, ..w });
    let new = plan.walls.len();
    for o in plan.openings.iter_mut().filter(|o| o.wall == i) {
        let s = o.at as f64;
        if (s - cut).abs() < o.wide as f64 * 0.5 {
            return Err(IN_THE_WAY);
        }
        let (length, s) = if s > cut { (second.length(), s - cut) } else { (first.length(), s) };
        if s != o.at as f64 {
            o.wall = new;
        }
        o.at = fit(s, o.wide, length as f64).ok_or(IN_THE_WAY)?;
    }
    plan.walls[i] = first;
    plan.walls.push(second);
    Ok(())
}

/// Puts a wall in with its openings (their `wall` is not looked at). What runs on a wall already
/// there becomes that wall.
pub fn insert(plan: &mut Plan, wall: Wall, openings: &[Opening]) -> Result<(), Why> {
    let wall = Wall { a: weld(plan, wall.a), b: weld(plan, wall.b), ..wall };
    let (a, b) = ends(&wall);
    let length = geo::far(a, b);
    if length < SHORTEST as f64 {
        return Err(SHORT);
    }
    let mut cuts = vec![(0.0, wall.a), (length, wall.b)];
    for i in 0..plan.walls.len() {
        let w = plan.walls[i];
        let (c, d) = ends(&w);
        let mut own = Vec::new();
        cuts.extend([w.a, w.b].into_iter().filter(|q| on(a, b, p(*q))).map(|q| (geo::along(a, b, p(q)).0, q)));
        own.extend([wall.a, wall.b].into_iter().filter(|q| on(c, d, p(*q))));
        let crossed = crossing(a, b, c, d).map(geo::whole).filter(|x| own.is_empty() && on(c, d, p(*x)) && on(a, b, p(*x)));
        if let Some(x) = crossed {
            cuts.push((geo::along(a, b, p(x)).0, x));
            own.push(x);
        }
        // The furthest first: what is left keeps its place.
        own.sort_by(|x, y| geo::far(c, p(*y)).total_cmp(&geo::far(c, p(*x))));
        for q in own {
            split(plan, i, q)?;
        }
    }
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    cuts.dedup_by_key(|c| c.1);
    let mut left: Vec<Opening> = openings.to_vec();
    let mut rooms = None;
    for pair in cuts.windows(2) {
        let ((s0, q0), (s1, q1)) = (pair[0], pair[1]);
        let within = |o: &Opening| (o.at as f64) > s0 && (o.at as f64) <= s1;
        let mine: Vec<Opening> = left.iter().copied().filter(within).collect();
        left.retain(|o| !within(o));
        let there = plan.walls.iter().position(|w| (w.a, w.b) == (q0, q1) || (w.a, w.b) == (q1, q0));
        let (i, turned) = match there {
            None => {
                plan.walls.push(Wall { a: q0, b: q1, ..wall });
                (plan.walls.len() - 1, false)
            }
            Some(i) => {
                let turned = plan.walls[i].a != q0;
                // A side that looked at nothing takes the finish of the wall that comes on it.
                let looked = rooms.get_or_insert_with(|| closed(&plan.walls));
                let looks = |l: bool| looked.iter().any(|c: &Closed| c.sides.contains(&(i, l)));
                let (free_left, free_right) = (!looks(true), !looks(false));
                let (l, r) = (wall.coat(!turned), wall.coat(turned));
                let w = &mut plan.walls[i];
                if free_left {
                    w.wear(true, l);
                }
                if free_right {
                    w.wear(false, r);
                }
                (i, turned)
            }
        };
        let length = plan.walls[i].length() as f64;
        for o in mine {
            let (half, s) = (o.wide as f64 * 0.5, o.at as f64);
            if s - half < s0 - 1.0 || s + half > s1 + 1.0 {
                return Err(IN_THE_WAY);
            }
            let s = if turned { length - (s - s0) } else { s - s0 };
            let o = Opening { wall: i, at: fit(s, o.wide, length).ok_or(IN_THE_WAY)?, ..o };
            // Two doors on one another are one.
            if !plan.openings.iter().any(|p| meets(p, &o)) {
                plan.openings.push(o);
            }
        }
    }
    Ok(())
}

pub fn meets(a: &Opening, b: &Opening) -> bool {
    a.wall == b.wall && (a.at - b.at).abs() * 2 < a.wide + b.wide
}

/// Takes walls away, with their openings.
pub fn remove(plan: &mut Plan, gone: &[usize]) {
    let mut to = Vec::with_capacity(plan.walls.len());
    let mut n = 0;
    for i in 0..plan.walls.len() {
        to.push((!gone.contains(&i)).then_some(n));
        n += usize::from(!gone.contains(&i));
    }
    let mut i = 0;
    plan.walls.retain(|_| (to[i].is_some(), i += 1).0);
    plan.openings.retain_mut(|o| to.get(o.wall).copied().flatten().map(|w| o.wall = w).is_some());
}

/// The corners of a plan where two walls only go on in one line: what cutting a wall leaves.
pub fn idle(plan: &Plan) -> Vec<[i32; 2]> {
    let mut nodes: Vec<([i32; 2], [i32; 2])> = plan.walls.iter().flat_map(|w| [(w.a, w.b), (w.b, w.a)]).collect();
    nodes.sort_unstable();
    let same = nodes.chunk_by(|x, y| x.0 == y.0);
    same.filter(|c| c.len() == 2 && c[0].1 != c[1].1 && on(p(c[0].1), p(c[1].1), p(c[0].0))).map(|c| c[0].0).collect()
}

/// Where a wall can be cut near `s` along it: beside its openings, with a wall's length on both
/// sides.
pub fn cut_at(plan: &Plan, wall: usize, s: f64) -> Result<f64, Why> {
    let length = plan.walls[wall].length() as f64;
    let least = SHORTEST as f64 + 1.0;
    if length < least * 2.0 {
        return Err(SHORT);
    }
    let holes = || plan.openings.iter().filter(|o| o.wall == wall).map(|o| (o.at as f64, (o.wide as f64 * 0.5).ceil() + 1.0));
    let beside = holes().flat_map(|(at, half)| [at - half, at + half]);
    let free = |s: &f64| *s >= least && *s <= length - least && holes().all(|(at, half)| (s - at).abs() >= half);
    let best = std::iter::once(s.clamp(least, length - least)).chain(beside).filter(free);
    best.min_by(|a, b| (a - s).abs().total_cmp(&(b - s).abs())).ok_or(IN_THE_WAY)
}

/// Cuts a wall in two, `s` from its `a`.
pub fn cut(plan: &Plan, wall: usize, s: f64) -> Result<Plan, Why> {
    let (a, b) = ends(&plan.walls[wall]);
    let mut new = plan.clone();
    split(&mut new, wall, geo::whole(geo::add(a, geo::mul(geo::unit(geo::sub(b, a)), s))))?;
    settle(plan, &mut new);
    Ok(new)
}

/// The finishes of a wall gone along from `a` (`on`) or from `b`: its left, then its right.
fn faces(w: &Wall, on: bool) -> (Coat, Coat) {
    (w.coat(on), w.coat(!on))
}

/// The two walls that only meet at `corner`, in one line, are one again, as the longer was.
pub fn join(plan: &Plan, corner: [i32; 2]) -> Result<Plan, Why> {
    let mine: Vec<usize> = (0..plan.walls.len()).filter(|&i| plan.walls[i].a == corner || plan.walls[i].b == corner).collect();
    let &[i, j] = &mine[..] else {
        return Err(if mine.len() < 2 { "ce coin n'a qu'un mur" } else { "ce coin tient d'autres murs" });
    };
    if !idle(plan).contains(&corner) {
        return Err("ces deux murs font un angle : remets-les en ligne d'abord");
    }
    let mut new = plan.clone();
    let (long, short) = if plan.walls[i].length() >= plan.walls[j].length() { (i, j) } else { (j, i) };
    let like = plan.walls[long];
    // Gone along to the corner, then from it.
    let (left, right) = faces(&like, like.b == corner);
    let w = &mut new.walls[short];
    let on = w.a == corner;
    w.wear(on, left);
    w.wear(!on, right);
    w.thick = like.thick;
    let spared: Vec<[i32; 2]> = idle(plan).into_iter().filter(|q| *q != corner).collect();
    merge(&mut new, &spared);
    settle(plan, &mut new);
    Ok(new)
}

/// Two walls in line that only meet each other, alike, are one; but at the corners `spared`, that
/// the player made ([`idle`], before what is being done).
pub fn merge(plan: &mut Plan, spared: &[[i32; 2]]) {
    'again: loop {
        for i in 0..plan.walls.len() {
            for j in i + 1..plan.walls.len() {
                let (v, w) = (plan.walls[i], plan.walls[j]);
                let Some(q) = [v.a, v.b].into_iter().find(|q| *q == w.a || *q == w.b) else { continue };
                if spared.contains(&q) {
                    continue;
                }
                // Seen as v then w, going from v's far end to w's.
                let (v_on, w_on) = (v.b == q, w.a == q);
                let (from, to) = (if v_on { v.a } else { v.b }, if w_on { w.b } else { w.a });
                let alike = v.thick == w.thick && faces(&v, v_on) == faces(&w, w_on);
                if !alike || from == to || !on(p(from), p(to), p(q)) {
                    continue;
                }
                if plan.walls.iter().filter(|w| w.a == q || w.b == q).count() != 2 {
                    continue;
                }
                let (left, right) = faces(&v, v_on);
                let mut one = Wall { a: from, b: to, thick: v.thick, ..Wall::default() };
                one.wear(true, left);
                one.wear(false, right);
                let (first, whole) = (v.length() as f64, one.length() as f64);
                let mut fits = true;
                for o in &mut plan.openings {
                    let s = o.at as f64;
                    let s = match o.wall {
                        k if k == i && v_on => s,
                        k if k == i => first - s,
                        k if k == j && w_on => first + s,
                        k if k == j => first + w.length() as f64 - s,
                        _ => continue,
                    };
                    match fit(s, o.wide, whole) {
                        Some(at) => (o.wall, o.at) = (i, at),
                        None => fits = false,
                    }
                }
                plan.walls[i] = one;
                debug_assert!(fits, "a longer wall has the place of its halves");
                remove(plan, &[j]);
                continue 'again;
            }
        }
        return;
    }
}

/// What a plan the editor makes keeps to beyond [`Plan::check`].
pub fn neat(plan: &Plan) -> Result<(), Why> {
    for (i, v) in plan.walls.iter().enumerate() {
        let (a, b) = ends(v);
        for w in &plan.walls[i + 1..] {
            let (c, d) = ends(w);
            let (u, t) = (geo::unit(geo::sub(b, a)), geo::unit(geo::sub(d, c)));
            let shared = [v.a, v.b].into_iter().find(|q| *q == w.a || *q == w.b);
            if let Some(q) = shared {
                let out = |a: P, u: P| if a == p(q) { u } else { geo::mul(u, -1.0) };
                // Two walls out of one corner in nearly the same way.
                if geo::dot(out(a, u), out(c, t)) > 0.94 {
                    return Err(SHARP);
                }
                continue;
            }
            if crossing(a, b, c, d).is_some() || [w.a, w.b].iter().any(|q| on(a, b, p(*q))) || [v.a, v.b].iter().any(|q| on(c, d, p(*q))) {
                return Err(CROSSED);
            }
            if geo::cross(u, t).abs() < 0.26 {
                let ((s0, o0), (s1, o1)) = (geo::along(a, b, c), geo::along(a, b, d));
                let over = s0.max(s1).min(geo::far(a, b)) - s0.min(s1).max(0.0);
                if over > SAME && o0.abs().min(o1.abs()) < (v.thick + w.thick) as f64 * 0.5 + APART {
                    return Err(TIGHT);
                }
            }
        }
    }
    Ok(())
}

/// One entry of `rooms` for each closed room, in the finder's order, each with the finishes it had
/// (`before`: the plan it comes from). Points of `new` may have been moved with their walls.
pub fn settle(before: &Plan, new: &mut Plan) -> Vec<Closed> {
    let old = closed(&before.walls);
    let now = closed(&new.walls);
    let size = |r: &Room| old.iter().find(|c| c.has(p(r.at))).map_or(0.0, |c| c.area);
    let rooms = now.iter().map(|c| {
        let mut own: Vec<&Room> = new.rooms.iter().filter(|r| c.has(p(r.at))).collect();
        // Two rooms made one look like the larger.
        own.sort_by(|a, b| size(b).total_cmp(&size(a)));
        if let Some(r) = own.first() {
            return **r;
        }
        let at = c.middle();
        let was = old.iter().find(|c| c.has(p(at)));
        let like = was.and_then(|c| before.rooms.iter().find(|r| c.has(p(r.at))));
        like.map_or(Room { at, floor: BARE_FLOOR, ceiling: 0, ..Default::default() }, |r| Room { at, ..*r })
    });
    new.rooms = rooms.collect();
    now
}

/// The whole straight side of a room (`sides`: its [`Closed::sides`]) that wall `i` is part of.
pub fn run(plan: &Plan, sides: &[(usize, bool)], i: usize) -> Vec<usize> {
    let mut of = vec![i];
    let (a, b) = ends(&plan.walls[i]);
    loop {
        let more = sides.iter().map(|s| s.0).find(|&j| {
            let (c, d) = ends(&plan.walls[j]);
            let level = |q: P| geo::along(a, b, q).1.abs() <= SAME;
            let touches = of.iter().any(|&k| {
                let w = &plan.walls[k];
                [w.a, w.b].iter().any(|q| *q == plan.walls[j].a || *q == plan.walls[j].b)
            });
            !of.contains(&j) && level(c) && level(d) && touches
        });
        match more {
            Some(j) => of.push(j),
            None => return of,
        }
    }
}

/// Which way a run of walls is pulled: to the left of its first.
pub fn normal(plan: &Plan, run: &[usize]) -> P {
    let (a, b) = ends(&plan.walls[run[0]]);
    geo::left(geo::unit(geo::sub(b, a)))
}

/// Why a wall does not go there: nothing more that way (`Stop`), or only not just there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Stop(Why),
    Not(Why),
}

/// Pulls a run of walls by `by` centimetres along its [`normal`]. The walls joined to it stretch;
/// where one goes straight on, a new wall joins the two, so that every room stays closed.
pub fn pull(plan: &Plan, sizes: &Sizes, run: &[usize], by: f64) -> Result<Plan, Held> {
    use Held::{Not, Stop};
    let n = normal(plan, run);
    let u = geo::mul(geo::left(n), -1.0);
    let mut nodes: Vec<[i32; 2]> = run.iter().flat_map(|&i| [plan.walls[i].a, plan.walls[i].b]).collect();
    nodes.sort_unstable();
    nodes.dedup();
    let mut walls: Vec<Option<Wall>> = plan.walls.iter().copied().map(Some).collect();
    let mut changed: Vec<usize> = run.to_vec();
    let mut joints = Vec::new();
    let mut spared = idle(plan);
    for &node in &nodes {
        let others: Vec<usize> = (0..plan.walls.len())
            .filter(|i| !run.contains(i) && (plan.walls[*i].a == node || plan.walls[*i].b == node))
            .collect();
        let way = |i: usize| {
            let (a, b) = ends(&plan.walls[i]);
            geo::unit(geo::sub(b, a))
        };
        let slides = others.first().map(|&i| way(i)).filter(|v| {
            geo::dot(*v, n).abs() > 0.17 && others.iter().all(|&i| geo::cross(way(i), *v).abs() < 0.02)
        });
        let to = match slides {
            Some(v) => geo::whole(geo::add(p(node), geo::mul(v, by / geo::dot(v, n)))),
            None => geo::whole(geo::add(p(node), geo::mul(n, by))),
        };
        spared.iter_mut().filter(|q| **q == node).for_each(|q| *q = to);
        for &i in run {
            let w = walls[i].as_mut().expect("still there");
            for (end, was) in [(&mut w.a, plan.walls[i].a), (&mut w.b, plan.walls[i].b)] {
                if was == node {
                    *end = to;
                }
            }
        }
        if others.is_empty() {
            continue;
        }
        if slides.is_none() {
            let like = plan.walls[*run.iter().find(|&&i| plan.walls[i].a == node || plan.walls[i].b == node).unwrap_or(&run[0])];
            joints.push((node, to, like));
            continue;
        }
        for i in others {
            let Some(mut w) = walls[i] else { continue };
            for (end, was) in [(&mut w.a, plan.walls[i].a), (&mut w.b, plan.walls[i].b)] {
                if was == node {
                    *end = to;
                }
            }
            let (a, b) = ends(&w);
            if geo::far(a, b) > SAME && geo::dot(geo::sub(b, a), way(i)) <= 0.0 {
                return Err(Stop(TIGHT));
            }
            walls[i] = Some(w);
            changed.push(i);
        }
    }
    changed.sort_unstable();
    changed.dedup();
    let still: Vec<usize> = (0..plan.walls.len()).filter(|i| !changed.contains(i)).collect();
    let crosses = |a: [i32; 2], b: [i32; 2]| {
        still.iter().any(|&i| {
            let (c, d) = ends(&plan.walls[i]);
            crossing(p(a), p(b), c, d).is_some()
        })
    };
    let moved = |i: usize| walls[i].map(|w| (w.a, w.b));
    if changed.iter().filter_map(|&i| moved(i)).chain(joints.iter().map(|j| (j.0, j.1))).any(|(a, b)| crosses(a, b)) {
        return Err(Stop(CROSSED));
    }
    let mut new = plan.clone();
    remove(&mut new, &changed);
    // The pulled ones last: where they come on a wall that is there, that one is kept.
    changed.sort_by_key(|i| run.contains(i));
    for &i in &changed {
        let Some(w) = walls[i] else { continue };
        let own: Vec<Opening> = plan.openings.iter().copied().filter(|o| o.wall == i).collect();
        let length = geo::far(p(w.a), p(w.b));
        if length <= SAME {
            if !own.is_empty() {
                return Err(Not(NO_ROOM));
            }
            continue;
        }
        let shift = if run.contains(&i) { geo::mul(n, by) } else { [0.0; 2] };
        let mut seated = Vec::new();
        for o in own {
            let q = geo::add(spot(plan, &o).unwrap_or_default(), shift);
            let at = fit(geo::along(p(w.a), p(w.b), q).0, o.wide, length).ok_or(Not(NO_ROOM))?;
            let o = Opening { at, ..o };
            if seated.iter().any(|s| meets(s, &o)) {
                return Err(Not(NO_ROOM));
            }
            seated.push(o);
        }
        insert(&mut new, w, &seated).map_err(Not)?;
    }
    for (a, b, like) in joints {
        if geo::far(p(a), p(b)) <= SAME {
            continue;
        }
        // Its finishes follow round the corner: what was left of the pulled wall is left of it.
        let goes = geo::dot(geo::sub(p(like.b), p(like.a)), u) > 0.0;
        let starts = a == if goes { like.a } else { like.b };
        let (left, right) = faces(&like, goes == starts);
        let mut joint = Wall { a, b, ..like };
        joint.wear(true, left);
        joint.wear(false, right);
        insert(&mut new, joint, &[]).map_err(Not)?;
    }
    carry(plan, sizes, run, by, &mut new);
    merge(&mut new, &spared);
    let was = closed(&plan.walls).len();
    let now = settle(plan, &mut new);
    if now.len() < was {
        return Err(Stop(LOST));
    }
    Ok(new)
}

/// What stands against a pulled run goes with it, and what it comes upon is pushed.
fn carry(plan: &Plan, sizes: &Sizes, run: &[usize], by: f64, new: &mut Plan) {
    let n = normal(plan, run);
    let u = geo::mul(geo::left(n), -1.0);
    let from = p(plan.walls[run[0]].a);
    let of = |q: P| (geo::dot(geo::sub(q, from), u), geo::dot(geo::sub(q, from), n));
    let ends = run.iter().flat_map(|&i| [plan.walls[i].a, plan.walls[i].b]).map(|e| of(p(e)).0);
    let (s0, s1) = (ends.clone().fold(f64::MAX, f64::min), ends.fold(f64::MIN, f64::max));
    let half = plan.walls[run[0]].thick as f64 * 0.5;
    let shift = |q: P, deep: f64, holds: bool| {
        let (s, h) = of(q);
        if s < s0 - 1.0 || s > s1 + 1.0 {
            return [0.0; 2];
        }
        let ahead = h * by.signum();
        let go = if holds && h.abs() <= half + deep + 8.0 {
            by
        } else if ahead > 0.0 && ahead < by.abs() + half + deep {
            by.signum() * (by.abs() + half + deep) - h
        } else {
            0.0
        };
        geo::mul(n, go)
    };
    let step = |at: &mut [i32], by: P| {
        at[0] += by[0].round() as i32;
        at[1] += by[1].round() as i32;
    };
    for (o, i) in plan.items.iter().zip(&mut new.items) {
        let b = sizes.body(o);
        let d = shift(b.middle(), b.half_along(n), true);
        step(&mut i.at, d);
    }
    for (o, s) in plan.stairs.iter().zip(&mut new.stairs) {
        let b = Body::of_stair(o, stairs::rise(plan));
        step(&mut s.at, shift(b.middle(), b.half_along(n), true));
    }
    for (o, l) in plan.lights.iter().zip(&mut new.lights) {
        // A lamp's light goes with its lamp.
        let lamp = plan.items.iter().zip(&new.items).find(|(i, _)| body::lights(i, o));
        match lamp {
            Some((was, now)) => step(&mut l.at, [(now.at[0] - was.at[0]) as f64, (now.at[1] - was.at[1]) as f64]),
            None => step(&mut l.at, shift(p([o.at[0], o.at[1]]), 10.0, true)),
        }
    }
    for (o, r) in plan.rooms.iter().zip(&mut new.rooms) {
        step(&mut r.at, shift(p(o.at), 10.0, false));
    }
    for (o, s) in plan.stashes.iter().zip(&mut new.stashes) {
        step(&mut s.at, shift(p(o.at), 40.0, true));
    }
    for layer in Layer::ALL {
        for (o, h) in plan.hollows(layer).iter().zip(new.hollows_mut(layer)) {
            for (was, q) in o.points.iter().zip(&mut h.points) {
                step(q, shift(p(*was), 0.0, true));
            }
        }
    }
    step(&mut new.entry, shift(p(plan.entry), 40.0, false));
}

/// Moves a room, the ones inside it and all that is in them. A wall it shares stays with the
/// other room, and the one that leaves has its own.
pub fn move_room(plan: &Plan, room: usize, by: [i32; 2]) -> Result<Plan, Why> {
    let all = closed(&plan.walls);
    let Some(c) = all.get(room) else { return Err(LOST) };
    let goes: Vec<bool> = all.iter().enumerate().map(|(i, r)| i == room || c.holes.iter().any(|h| r.outline.iter().any(|q| h.contains(q)) || geo::inside(h, p(r.outline[0])))).collect();
    let looks = |w: usize, l: bool| all.iter().position(|r| r.sides.contains(&(w, l)));
    let (mut own, mut shared) = (Vec::new(), Vec::new());
    for (r, _) in all.iter().zip(&goes).filter(|g| *g.1) {
        for &(w, l) in &r.sides {
            let list = if looks(w, !l).is_some_and(|o| !goes[o]) { &mut shared } else { &mut own };
            if !list.contains(&w) {
                list.push(w);
            }
        }
    }
    let shift = |q: [i32; 2]| [q[0].saturating_add(by[0]), q[1].saturating_add(by[1])];
    let mut new = plan.clone();
    remove(&mut new, &own);
    for &i in own.iter().chain(&shared) {
        let w = plan.walls[i];
        let w = Wall { a: shift(w.a), b: shift(w.b), ..w };
        let hits = |q: &Wall| {
            let ((a, b), (c, d)) = (ends(&w), ends(q));
            crossing(a, b, c, d).is_some()
        };
        if plan.walls.iter().enumerate().any(|(j, q)| !own.contains(&j) && hits(q)) {
            return Err(CROSSED);
        }
        let doors: Vec<Opening> = plan.openings.iter().copied().filter(|o| o.wall == i && own.contains(&i)).collect();
        insert(&mut new, w, &doors)?;
    }
    let within = |q: [i32; 2]| all.iter().zip(&goes).any(|(r, g)| *g && r.has(p(q)));
    let move_it = |at: &mut [i32]| {
        if within([at[0], at[1]]) {
            (at[0], at[1]) = (at[0].saturating_add(by[0]), at[1].saturating_add(by[1]));
        }
    };
    new.items.iter_mut().for_each(|i| move_it(&mut i.at));
    new.stairs.iter_mut().for_each(|s| move_it(&mut s.at));
    new.lights.iter_mut().for_each(|l| move_it(&mut l.at));
    new.stashes.iter_mut().for_each(|s| move_it(&mut s.at));
    new.rooms.iter_mut().for_each(|r| move_it(&mut r.at));
    move_it(&mut new.entry);
    for layer in Layer::ALL {
        for (o, h) in plan.hollows(layer).iter().zip(new.hollows_mut(layer)) {
            if within(geo::whole(o.inside())) {
                h.points.iter_mut().for_each(|q| *q = shift(*q));
            }
        }
    }
    // Where they were, and where they go.
    let was = idle(plan);
    let spared: Vec<[i32; 2]> = was.iter().copied().chain(was.iter().map(|q| shift(*q))).collect();
    merge(&mut new, &spared);
    if settle(plan, &mut new).len() < all.len() {
        return Err(LOST);
    }
    Ok(new)
}
