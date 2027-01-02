//! What a tool or a property does to a plan, beside its walls. Each gives the plan it makes.

use super::Thing;
use super::body::{self, Body, Sizes};
use super::closed::Closed;
use super::geo::{self, P, p};
use super::graph::{self, Why, ends};
use super::{place, stairs};
use crate::catalogue::{self, Place};
use crate::page::{Face, Set};
use crate::plan::{Coat, Hole, FLIGHTS, Light, Plan, Stair};
use crate::uses::{LOOKS, Look};

pub const NOTHING: Why = "rien à changer ici";
pub const ARRIVAL: Why = "il faut une arrivée : déplace-la";

/// Moves an object, and the light of a lamp with it.
pub fn item_to(plan: &mut Plan, index: usize, to: crate::plan::Item) {
    let was = plan.items[index];
    for l in plan.lights.iter_mut().filter(|l| body::lights(&was, l)) {
        let off = geo::sub(p([l.at[0], l.at[1]]), p([was.at[0], was.at[1]]));
        let q = geo::whole(geo::add(p([to.at[0], to.at[1]]), geo::turned(off, (to.turn - was.turn) as f64)));
        l.at = [q[0], q[1], (l.at[2] + to.at[2] - was.at[2]).clamp(0, plan.height)];
    }
    plan.items[index] = to;
}

/// The light that comes with a lamp.
pub fn light_of(plan: &Plan, sizes: &Sizes, item: &crate::plan::Item) -> Option<Light> {
    let o = catalogue::find(item.model).filter(|o| o.category == catalogue::Category::Lighting)?;
    let b = sizes.body(item);
    let front = geo::turned([0.0, -1.0], b.turn);
    let (q, z) = match o.place {
        Place::Wall => (geo::add(b.at, geo::mul(front, b.reach(front) + 6.0)), b.top() + 4.0),
        Place::Ceiling => (b.middle(), b.bottom() - 8.0),
        _ => (b.middle(), b.top() - 10.0),
    };
    let q = geo::whole(q);
    let reach = if o.place == Place::Small { 450 } else { 700 };
    let light = Light { at: [q[0], q[1], (z.round() as i32).clamp(0, plan.height)], colour: [255, 226, 190], power: 40, reach };
    body::lights(item, &light).then_some(light)
}

fn without_items(plan: &mut Plan, gone: impl Fn(usize) -> bool) {
    let lamps: Vec<_> = plan.items.iter().enumerate().filter(|(i, _)| gone(*i)).map(|(_, i)| *i).collect();
    plan.lights.retain(|l| !lamps.iter().any(|i| body::lights(i, l)));
    let mut n = 0;
    plan.items.retain(|_| (!gone(n), n += 1).0);
}

pub fn take_away(plan: &Plan, closed: &[Closed], what: Thing) -> Result<Plan, Why> {
    let mut new = plan.clone();
    match what {
        Thing::Entry => return Err(ARRIVAL),
        Thing::Item(i) => without_items(&mut new, |j| j == i),
        Thing::Light(i) => drop(new.lights.remove(i)),
        Thing::Opening(i) => drop(new.openings.remove(i)),
        Thing::Stair(i) => drop(new.stairs.remove(i)),
        Thing::Stash(i) => drop(new.stashes.remove(i)),
        Thing::Hollow { layer, index } => drop(new.hollows_mut(layer).remove(index)),
        Thing::Wall { wall, .. } => {
            let (a, b) = ends(&plan.walls[wall]);
            let thick = plan.walls[wall].thick as f64;
            // What hung on it has nothing to hang on.
            let hung: Vec<bool> = (plan.items.iter())
                .map(|i| {
                    let mural = catalogue::find(i.model).is_some_and(|o| o.place == Place::Wall);
                    mural && geo::away(a, b, p([i.at[0], i.at[1]])) < thick * 0.5 + 6.0
                })
                .collect();
            without_items(&mut new, |j| hung[j]);
            graph::remove(&mut new, &[wall]);
        }
        Thing::Room(r) => {
            let c = closed.get(r).ok_or(NOTHING)?;
            let others = |w: usize| closed.iter().enumerate().any(|(i, o)| i != r && o.sides.iter().any(|s| s.0 == w));
            let own: Vec<usize> = c.sides.iter().map(|s| s.0).filter(|w| !others(*w)).collect();
            let within: Vec<bool> = plan.items.iter().map(|i| c.has(p([i.at[0], i.at[1]]))).collect();
            without_items(&mut new, |j| within[j]);
            new.stairs.retain(|s| !c.has(p(s.at)));
            new.stashes.retain(|s| !c.has(p(s.at)));
            for layer in crate::hollow::Layer::ALL {
                new.hollows_mut(layer).retain(|h| !c.has(h.inside()));
            }
            new.lights.retain(|l| !c.has(p([l.at[0], l.at[1]])));
            graph::remove(&mut new, &own);
        }
    }
    graph::merge(&mut new, &graph::idle(plan));
    graph::settle(plan, &mut new);
    Ok(new)
}

/// The wall one sees from a room, from corner to corner: rooms behind it cut it in several, and one
/// does not see that. Cut by hand, with nothing on the other side, it is two.
pub fn seen(plan: &Plan, closed: &[Closed], one: (usize, bool)) -> Vec<(usize, bool)> {
    let mut of = vec![one];
    let Some(room) = closed.iter().find(|c| c.sides.contains(&one)) else { return of };
    let (a, b) = ends(&plan.walls[one.0]);
    let level = |q: [i32; 2]| geo::along(a, b, p(q)).1.abs() <= 1.5;
    let goes_on = |of: &[(usize, bool)], w: usize| {
        let points = |i: usize| [plan.walls[i].a, plan.walls[i].b];
        let at = points(w).into_iter().find(|q| of.iter().any(|s| points(s.0).contains(q)));
        at.is_some_and(|q| {
            let mut behind = (0..plan.walls.len()).filter(|&i| i != w && points(i).contains(&q) && !of.iter().any(|s| s.0 == i)).peekable();
            behind.peek().is_some() && behind.all(|i| room.sides.iter().all(|s| s.0 != i))
        })
    };
    while let Some(next) = (room.sides.iter()).find(|s| !of.contains(s) && level(plan.walls[s.0].a) && level(plan.walls[s.0].b) && goes_on(&of, s.0)) {
        of.push(*next);
    }
    of
}

/// What a brush changes of a finish: which one it is, which way it goes, or both.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Dab {
    pub finish: Option<u8>,
    pub turn: Option<i32>,
}

impl Dab {
    pub fn finish(f: u8) -> Dab {
        Dab { finish: Some(f), turn: None }
    }

    pub fn way(to: i32) -> Dab {
        Dab { finish: None, turn: Some(geo::round_turn(f64::from(to)).round() as i32) }
    }

    fn on(self, finish: &mut u8, turn: &mut i32) {
        (*finish, *turn) = (self.finish.unwrap_or(*finish), self.turn.unwrap_or(*turn));
    }

    /// Of something that may have none of its own, and what it shows then.
    pub fn on_hollow(self, h: &mut crate::hollow::Hollow, own: Coat) {
        if h.finish.is_none() {
            (h.finish, h.turn) = (Some(own.finish), own.turn);
        }
        (h.finish, h.turn) = (self.finish.or(h.finish), self.turn.unwrap_or(h.turn));
    }
}

/// Paints what a side of a wall or a room's floor stands for. `side`: the wall pointed at.
pub fn paint(plan: &mut Plan, closed: &[Closed], on: Face, dab: Dab, side: Option<(usize, bool)>, room: Option<usize>) -> Result<(), Why> {
    let coat = |plan: &mut Plan, (w, left): (usize, bool)| {
        let w = &mut plan.walls[w];
        if left { dab.on(&mut w.left, &mut w.left_turn) } else { dab.on(&mut w.right, &mut w.right_turn) }
    };
    if let (Face::Wall, Some(s)) = (on, side) {
        seen(plan, closed, s).into_iter().for_each(|s| coat(plan, s));
        return Ok(());
    }
    let room = room.or_else(|| side.and_then(|s| closed.iter().position(|c| c.sides.contains(&s)))).ok_or(place::OUT)?;
    match on {
        Face::Wall => return Err("vise un mur"),
        Face::Walls => closed[room].sides.iter().for_each(|s| coat(plan, *s)),
        Face::Floor | Face::Ceiling => {
            let r = plan.rooms.get_mut(room).ok_or(NOTHING)?;
            if on == Face::Floor { dab.on(&mut r.floor, &mut r.floor_turn) } else { dab.on(&mut r.ceiling, &mut r.ceiling_turn) }
        }
        Face::Leaf | Face::Frame => return Err("vise une porte ou une fenêtre"),
    }
    Ok(())
}

/// The finish of a door, or of what goes around an opening. A passage has neither.
pub fn dress(plan: &mut Plan, i: usize, on: Face, finish: u8) -> Result<(), Why> {
    let o = plan.openings.get_mut(i).ok_or(NOTHING)?;
    match (on, o.kind) {
        (Face::Leaf, Hole::Door) => o.leaf = Some(finish),
        (Face::Leaf, _) => return Err("seule une porte a un battant"),
        (Face::Frame, Hole::Door | Hole::Window) => o.frame = Some(finish),
        _ => return Err("un passage n'a pas de cadre"),
    }
    Ok(())
}

/// Walls, floor and ceiling of a room at once.
pub fn wear(plan: &mut Plan, closed: &[Closed], room: usize, look: &Look) -> Result<(), Why> {
    for (on, finish) in [(Face::Walls, look.walls), (Face::Floor, look.floor), (Face::Ceiling, look.ceiling)] {
        paint(plan, closed, on, Dab::finish(finish), None, Some(room))?;
    }
    Ok(())
}

/// Along the wall of an opening, its place kept when it still fits.
fn reseat(plan: &mut Plan, i: usize) -> Result<(), Why> {
    let o = plan.openings[i];
    plan.openings[i].at = place::slot(plan, o.wall, o.at as f64, o.wide, Some(i)).ok_or(place::FULL_WALL)?;
    Ok(())
}

/// Stairs just out of the walls they come into.
pub fn clear_of(plan: &Plan, closed: &[Closed], stair: Stair, rise: i32) -> Stair {
    let body = Body::of_stair(&stair, rise);
    let body = room_near(plan, closed, body.middle()).map_or(body, |r| place::clear(plan, &closed[r], body));
    Stair { at: geo::whole(body.at), ..stair }
}

/// A property of what is selected; the turn of an object is [`super::Editor::turned`]'s.
pub fn set(plan: &Plan, closed: &[Closed], sizes: &Sizes, what: Option<Thing>, set: Set) -> Result<Plan, Why> {
    let mut new = plan.clone();
    if let Set::Height { to } = set {
        let by = to.saturating_sub(plan.height);
        new.height = to;
        // What hangs from the ceiling goes with it; what stands under it stays under it.
        for i in &mut new.items {
            let hangs = catalogue::find(i.model).is_some_and(|o| o.place == Place::Ceiling);
            i.at[2] = if hangs { i.at[2].saturating_add(by) } else { i.at[2] }.clamp(0, to.max(0));
        }
        for l in &mut new.lights {
            let hangs = plan.height - l.at[2] <= 60;
            l.at[2] = if hangs { l.at[2].saturating_add(by) } else { l.at[2] }.clamp(0, to.max(0));
        }
        for h in &mut new.ceilings {
            h.up = h.up.max(crate::hollow::HEADROOM.saturating_sub(to));
        }
        // Stairs that go higher are longer.
        if crate::plan::HEIGHTS.contains(&to) {
            for s in &mut new.stairs {
                *s = clear_of(plan, closed, *s, to + crate::plan::SLAB);
            }
        }
        return Ok(new);
    }
    match (what.ok_or(NOTHING)?, set) {
        (Thing::Wall { wall, .. }, Set::Thick { to }) => new.walls[wall].thick = to,
        (Thing::Wall { wall, left }, Set::Wall { finish }) => paint(&mut new, closed, Face::Wall, Dab::finish(finish), Some((wall, left)), None)?,
        (Thing::Wall { wall, left }, Set::Way { on: Face::Wall, to }) => paint(&mut new, closed, Face::Wall, Dab::way(to), Some((wall, left)), None)?,
        (Thing::Room(r), Set::Way { on: on @ (Face::Walls | Face::Floor | Face::Ceiling), to }) => paint(&mut new, closed, on, Dab::way(to), None, Some(r))?,
        (Thing::Room(r), Set::Wall { finish }) => paint(&mut new, closed, Face::Walls, Dab::finish(finish), None, Some(r))?,
        (Thing::Room(r), Set::Floor { finish }) => paint(&mut new, closed, Face::Floor, Dab::finish(finish), None, Some(r))?,
        (Thing::Room(r), Set::Ceiling { finish }) => paint(&mut new, closed, Face::Ceiling, Dab::finish(finish), None, Some(r))?,
        (Thing::Room(r), Set::Use { is }) => new.rooms.get_mut(r).ok_or(NOTHING)?.is = is,
        (Thing::Room(r), Set::Look { look }) => wear(&mut new, closed, r, LOOKS.get(look).ok_or(NOTHING)?)?,
        (Thing::Opening(i), Set::Leaf { finish }) => dress(&mut new, i, Face::Leaf, finish)?,
        (Thing::Opening(i), Set::Frame { finish }) => dress(&mut new, i, Face::Frame, finish)?,
        (Thing::Opening(i), Set::Swing { to }) => new.openings[i].swing = to,
        (Thing::Opening(i), Set::Shut { on }) if new.openings[i].kind == Hole::Door => new.openings[i].shut = on,
        (Thing::Opening(i), set) => {
            let o = &mut new.openings[i];
            match set {
                Set::Style { style, wide, high, sill } => (o.style, o.wide, o.high, o.sill) = (style, wide, high, sill),
                Set::Wide { to } => o.wide = to,
                Set::High { to } => o.high = to.min(plan.height.saturating_sub(o.sill)),
                Set::Sill { to } => o.sill = to.min(plan.height.saturating_sub(o.high)),
                _ => return Err(NOTHING),
            }
            if !(40..=600).contains(&o.wide) {
                return Err(place::FULL_WALL);
            }
            reseat(&mut new, i)?;
        }
        (Thing::Stair(i), Set::Floor { finish }) => new.stairs[i].finish = finish,
        (Thing::Stair(i), set) => {
            let s = &mut new.stairs[i];
            match set {
                Set::Flight { flight, ladder } => {
                    // A ladder has a finish of its own kind, and gives the steps' back.
                    if ladder != s.ladder {
                        s.finish = if ladder { stairs::WOOD } else { graph::BARE_FLOOR };
                    }
                    (s.flight, s.ladder) = (flight, ladder);
                }
                Set::Wide { to } if !s.ladder => s.wide = to.clamp(*FLIGHTS.start(), *FLIGHTS.end()),
                Set::Turn { to } => s.turn = geo::round_turn(to as f64) as i32,
                _ => return Err(NOTHING),
            }
            *s = clear_of(plan, closed, *s, stairs::rise(plan));
        }
        (Thing::Item(i), Set::Lift { to }) => {
            let item = plan.items[i];
            let b = sizes.body(&item);
            let z = item.at[2] + (to as f64 - b.bottom()).round() as i32;
            item_to(&mut new, i, crate::plan::Item { at: [item.at[0], item.at[1], z.clamp(0, plan.height)], ..item });
        }
        (Thing::Light(i), set) => {
            let l = &mut new.lights[i];
            match set {
                Set::Colour { to } => l.colour = to,
                Set::Power { to } => l.power = to,
                Set::Reach { to } => l.reach = to,
                Set::Lift { to } => l.at[2] = to.clamp(0, plan.height),
                _ => return Err(NOTHING),
            }
        }
        (Thing::Entry, Set::Turn { to }) => new.facing = geo::round_turn(to as f64) as i32,
        _ => return Err(NOTHING),
    }
    Ok(new)
}

/// The room a point is in, or the nearest one when it is in the thickness of a wall.
pub fn room_near(plan: &Plan, closed: &[Closed], q: P) -> Option<usize> {
    closed.iter().position(|c| c.has(q)).or_else(|| {
        let near = plan.walls.iter().enumerate().find(|(_, w)| {
            let (a, b) = ends(w);
            geo::away(a, b, q) <= w.thick as f64 * 0.5 + 1.0
        });
        near.and_then(|(i, _)| closed.iter().position(|c| c.sides.iter().any(|s| s.0 == i)))
    })
}
