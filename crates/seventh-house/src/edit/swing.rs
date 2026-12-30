//! A corner taken elsewhere, with all the walls that hold it.

use super::body::{self, Body, Sizes};
use super::closed::closed;
use super::geo::{self, P, p};
use super::graph::{self, CROSSED, LOST, NO_ROOM, Why, ends};
use super::{change, stairs};
use crate::catalogue::{self, Place};
use crate::hollow::Layer;
use crate::plan::{Item, Opening, Plan, Wall};

/// What is no further than this from a wall stands against it.
const AGAINST: f64 = 8.0;
const SAME: f64 = 1.5;

/// A wall that turns about its other end.
struct Swing {
    fixed: P,
    was: P,
    now: P,
    half: f64,
}

/// The walls of a corner, and the other end of each.
pub fn holding(plan: &Plan, corner: [i32; 2]) -> Vec<(usize, [i32; 2])> {
    let far = |w: &Wall| if w.a == corner { Some(w.b) } else { (w.b == corner).then_some(w.a) };
    plan.walls.iter().enumerate().filter_map(|(i, w)| far(w).map(|o| (i, o))).collect()
}

/// Takes a corner to `to`. Openings keep how far they are from the end that stays, what stands
/// against a wall stays against it, and what is in the way is pushed.
pub fn corner(plan: &Plan, sizes: &Sizes, corner: [i32; 2], to: [i32; 2]) -> Result<Plan, Why> {
    let mine = holding(plan, corner);
    if corner == to || mine.is_empty() {
        return Ok(plan.clone());
    }
    let (from, at) = (p(corner), p(to));
    for (_, w) in plan.walls.iter().enumerate().filter(|(j, _)| mine.iter().all(|m| m.0 != *j)) {
        let (c, d) = ends(w);
        for &(_, o) in &mine {
            let jumped = |q: [i32; 2]| mine.iter().all(|m| m.1 != q) && geo::within([p(o), from, at], p(q), SAME);
            if graph::crossing(p(o), at, c, d).is_some() || jumped(w.a) || jumped(w.b) {
                return Err(CROSSED);
            }
        }
    }
    // A room is not turned inside out.
    let rooms = closed(&plan.walls);
    for line in rooms.iter().flat_map(|c| std::iter::once(&c.outline).chain(&c.holes)).filter(|l| l.contains(&corner)) {
        let moved: Vec<[i32; 2]> = line.iter().map(|q| if *q == corner { to } else { *q }).collect();
        let (was, now) = (geo::area(line), geo::area(&moved));
        if was.abs() > 1.0 && now * was.signum() <= 1.0 {
            return Err(LOST);
        }
    }

    let mut new = plan.clone();
    graph::remove(&mut new, &mine.iter().map(|m| m.0).collect::<Vec<_>>());
    let mut swings = Vec::new();
    for &(i, o) in &mine {
        let was = plan.walls[i];
        let first = was.a == corner;
        let w = if first { Wall { a: to, ..was } } else { Wall { b: to, ..was } };
        let own: Vec<Opening> = plan.openings.iter().copied().filter(|q| q.wall == i).collect();
        let (before, length) = (was.length() as f64, w.length() as f64);
        if length <= SAME {
            if !own.is_empty() {
                return Err(NO_ROOM);
            }
            continue;
        }
        let mut seated: Vec<Opening> = Vec::new();
        for q in own {
            let s = if first { length - (before - q.at as f64) } else { q.at as f64 };
            let q = Opening { at: graph::fit(s, q.wide, length).ok_or(NO_ROOM)?, ..q };
            if seated.iter().any(|s| graph::meets(s, &q)) {
                return Err(NO_ROOM);
            }
            seated.push(q);
        }
        graph::insert(&mut new, w, &seated)?;
        swings.push(Swing { fixed: p(o), was: from, now: at, half: w.thick as f64 * 0.5 });
    }
    follow(plan, sizes, &swings, &mut new);
    // The corner taken stays one, in line or not.
    let spared: Vec<[i32; 2]> = graph::idle(plan).into_iter().chain([to]).collect();
    graph::merge(&mut new, &spared);
    if graph::settle(plan, &mut new).len() < rooms.len() {
        return Err(LOST);
    }
    Ok(new)
}

/// Where the middle of something goes; `deep` is half of how deep it is along a way, `holds`
/// whether it stays against a wall. Second, by how much the wall it is against turned.
fn goes(swings: &[Swing], q: P, deep: impl Fn(P) -> f64, holds: bool) -> (P, f64) {
    let line = |to: P, s: &Swing| geo::unit(geo::sub(to, s.fixed));
    let against = |s: &Swing| {
        let (along, off) = geo::along(s.fixed, s.was, q);
        let gap = off.abs() - s.half - deep(geo::left(line(s.was, s)));
        (along > -1.0 && along < geo::far(s.fixed, s.was) + 1.0 && gap <= AGAINST).then_some(gap)
    };
    let near = swings.iter().enumerate().filter(|_| holds).filter_map(|(i, s)| against(s).map(|g| (i, g)));
    let held = near.min_by(|a, b| a.1.total_cmp(&b.1));
    let (mut at, mut turned) = (q, 0.0);
    if let Some((i, gap)) = held {
        let s = &swings[i];
        let (u, n) = (line(s.now, s), geo::left(line(s.now, s)));
        let (along, off) = geo::along(s.fixed, s.was, q);
        let along = along.clamp(0.0, geo::far(s.fixed, s.now));
        at = geo::add(s.fixed, geo::add(geo::mul(u, along), geo::mul(n, off.signum() * (s.half + deep(n) + gap))));
        let was = line(s.was, s);
        turned = geo::cross(was, u).atan2(geo::dot(was, u)).to_degrees();
    }
    for _ in 0..2 {
        for s in swings {
            let side = geo::along(s.fixed, s.was, q).1.signum();
            let (u, n) = (line(s.now, s), geo::left(line(s.now, s)));
            let (along, off) = geo::along(s.fixed, s.now, at);
            let (most, reach) = (s.half + deep(n), deep(u));
            let beside = along > -reach && along < geo::far(s.fixed, s.now) + reach && (off * side).abs() < most;
            if beside || geo::within([s.fixed, s.was, s.now], at, 0.0) && off * side < most {
                at = geo::add(at, geo::mul(n, side * (most - off * side)));
            }
        }
    }
    (at, turned)
}

/// All that is on the floor goes with the walls that turn.
fn follow(plan: &Plan, sizes: &Sizes, swings: &[Swing], new: &mut Plan) {
    for (i, o) in plan.items.iter().enumerate() {
        let mut b = sizes.body(o);
        let (at, turned) = goes(swings, b.middle(), |n| b.half_along(n), true);
        // What hangs on a wall looks where the wall does; what stands keeps the turn it was given.
        if catalogue::find(o.model).is_some_and(|m| m.place == Place::Wall) {
            b.turn = geo::round_turn(b.turn + turned).round();
        }
        if at != b.middle() || b.turn != o.turn as f64 {
            b.put(at);
            let q = geo::whole(b.at);
            change::item_to(new, i, Item { at: [q[0], q[1], o.at[2]], turn: b.turn as i32, ..*o });
        }
    }
    let round = |at: &mut [i32], deep: f64, holds: bool| {
        let q = p([at[0], at[1]]);
        let to = goes(swings, q, |_| deep, holds).0;
        if to != q {
            let to = geo::whole(to);
            (at[0], at[1]) = (to[0], to[1]);
        }
    };
    for (l, n) in plan.lights.iter().zip(&mut new.lights) {
        // A lamp's went with it.
        if !plan.items.iter().any(|i| body::lights(i, l)) {
            round(&mut n.at, 10.0, true);
        }
    }
    new.rooms.iter_mut().for_each(|r| round(&mut r.at, 10.0, false));
    new.stashes.iter_mut().for_each(|s| round(&mut s.at, 40.0, true));
    round(&mut new.entry, 40.0, false);
    for layer in Layer::ALL {
        new.hollows_mut(layer).iter_mut().flat_map(|h| &mut h.points).for_each(|q| round(q, 0.0, true));
    }
    for s in &mut new.stairs {
        let b = Body::of_stair(s, stairs::rise(plan));
        s.at = geo::whole(goes(swings, b.middle(), |n| b.half_along(n), true).0);
    }
}
