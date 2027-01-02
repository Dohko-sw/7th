//! Stairs: where they can be, what of them is under the pointer, which way they go up.

use super::body::{Body, Sizes};
use super::closed::{Closed, closed};
use super::geo::{self, P, p};
use super::graph::Why;
use super::place::{self, OUT};
use super::ray::Ray;
use crate::catalogue::{self, Place};
use crate::ladder;
use crate::plan::{Flight, MOST_STOREYS, Plan, SLAB, Stair, TREAD};

pub const THROUGH: Why = "un escalier est contre ce mur";
pub const TWO: Why = "deux escaliers se chevauchent";
pub const ABOVE: Why = "un mur de l'étage est au-dessus de l'escalier";
pub const NOWHERE: Why = "l'escalier arrive hors des pièces de l'étage";
pub const TAKEN: Why = "un escalier est là";
pub const WALLED: Why = "un mur de l'étage est devant l'échelle";
pub const BESIDE: Why = "on descend de l'échelle ici";
/// What a ladder is made of until another finish is chosen: "Bois clair".
pub const WOOD: u8 = 16;
/// How far past the last step there must be a floor to step on.
const LANDING: f64 = 30.0;
/// What two things side by side can seem to share, once on whole centimetres.
const TOUCH: f64 = 2.0;

/// From a floor to the one above.
pub fn rise(floor: &Plan) -> i32 {
    floor.height + SLAB
}

/// Whether something on the floor and a rectangle of stairs share a place.
pub fn meets(stairs: &[P; 4], what: &[P; 4]) -> bool {
    geo::deep(stairs, what) > TOUCH
}

/// Where one steps off, on the floor above.
pub fn off(s: &Stair, rise: i32) -> P {
    if s.ladder {
        return ladder::off(s);
    }
    let way = way(s, rise);
    let [from, to] = [way.len() - 2, way.len() - 1].map(|i| [way[i][0], way[i][1]]);
    geo::add(to, geo::mul(geo::unit(geo::sub(to, from)), LANDING))
}

/// No wall goes through stairs, on their floor or in the hole over them, no two meet, and they come
/// up in a room.
pub fn fit(house: &Plan) -> Result<(), Why> {
    let mut floor = (house.height, &house.walls, &house.stairs);
    for n in 0..house.storeys() {
        let next = house.above.get(n).map(|s| (s.height, &s.walls, &s.stairs));
        let rooms = next.filter(|_| !floor.2.is_empty()).map(|f| closed(f.1));
        let all: Vec<[P; 4]> = floor.2.iter().map(|s| s.corners(floor.0 + SLAB)).collect();
        for (i, s) in all.iter().enumerate() {
            if floor.1.iter().any(|w| meets(s, &place::foot(w))) {
                return Err(THROUGH);
            }
            if all[..i].iter().any(|t| meets(s, t)) {
                return Err(TWO);
            }
            if next.is_some_and(|f| f.1.iter().any(|w| meets(s, &place::foot(w)))) {
                return Err(ABOVE);
            }
            if rooms.as_ref().is_some_and(|r| !r.iter().any(|c| c.has(off(&floor.2[i], floor.0 + SLAB)))) {
                return Err(NOWHERE);
            }
            let lands = floor.2[i].ladder.then(|| ladder::landing(&floor.2[i]));
            if lands.is_some_and(|l| next.is_some_and(|f| f.1.iter().any(|w| meets(&l, &place::foot(w))))) {
                return Err(WALLED);
            }
        }
        let Some(f) = next else { break };
        floor = f;
    }
    Ok(())
}

/// Stairs around `q`, against the wall near them unless `free`, and why they cannot be there.
/// `index`: those of the plan that are moved.
pub fn seat(house: &Plan, at: usize, floor: &Plan, closed: &[Closed], sizes: &Sizes, stair: Stair, index: Option<usize>, q: P, grid: i32, free: bool) -> (Stair, Result<(), Why>) {
    let mut body = Body::of_stair(&stair, rise(floor));
    body.put(q);
    if let (false, Some(r)) = (free, closed.iter().position(|c| c.has(q))) {
        body = place::stand(floor, &closed[r], body, q, grid, false, &[]);
    }
    let stair = Stair { at: geo::whole(body.at), ..stair };
    (stair, allowed(house, at, floor, closed, sizes, &stair, index))
}

/// Why stairs cannot be there, seen as they would be placed.
pub fn allowed(house: &Plan, at: usize, floor: &Plan, closed: &[Closed], sizes: &Sizes, stair: &Stair, index: Option<usize>) -> Result<(), Why> {
    if at + 1 >= MOST_STOREYS {
        return Err("c'est déjà le dernier étage possible");
    }
    if !closed.iter().any(|c| c.has(p(stair.at))) {
        return Err(OUT);
    }
    let own = stair.corners(rise(floor));
    if floor.walls.iter().any(|w| meets(&own, &place::foot(w))) {
        return Err("un mur est sur le passage");
    }
    let mut others = floor.stairs.iter().enumerate().filter(|(i, _)| Some(*i) != index);
    if others.any(|(_, s)| meets(&own, &s.corners(rise(floor)))) {
        return Err(TWO);
    }
    let stands = |i: &&crate::plan::Item| catalogue::find(i.model).is_none_or(|o| matches!(o.place, Place::Floor | Place::Small));
    let on = |items: &[crate::plan::Item]| {
        items.iter().filter(stands).any(|i| meets(&own, &sizes.body(i).corners()))
    };
    if on(&floor.items) {
        return Err("un meuble est sur le passage");
    }
    if let Some(s) = house.above.get(at) {
        if s.walls.iter().any(|w| meets(&own, &place::foot(w))) {
            return Err(ABOVE);
        }
        if !self::closed(&s.walls).iter().any(|c| c.has(off(stair, rise(floor)))) {
            return Err(NOWHERE);
        }
        if on(&s.items) {
            return Err("un meuble de l'étage est au-dessus");
        }
        if stair.ladder {
            let lands = ladder::landing(stair);
            if s.walls.iter().any(|w| meets(&lands, &place::foot(w))) {
                return Err(WALLED);
            }
            if s.items.iter().filter(stands).any(|i| meets(&lands, &sizes.body(i).corners())) {
                return Err("un meuble de l'étage est devant l'échelle");
            }
        }
    }
    Ok(())
}

/// Whether something can stand on the floor there: not on stairs, nor over those that come up.
pub fn stands(house: &Plan, at: usize, floor: &Plan, what: &[P; 4]) -> Result<(), Why> {
    if floor.stairs.iter().any(|s| meets(&s.corners(rise(floor)), what)) {
        return Err(TAKEN);
    }
    if house.wells(at).iter().any(|w| meets(w, what)) {
        return Err("le vide de l'escalier est là");
    }
    let below = match at {
        0 => &[][..],
        1 => &house.stairs[..],
        n => house.above.get(n - 2).map_or(&[][..], |s| &s.stairs[..]),
    };
    if below.iter().any(|s| s.ladder && meets(&ladder::landing(s), what)) {
        return Err(BESIDE);
    }
    if floor.voids.iter().flat_map(crate::hollow::Hollow::pieces).any(|v| geo::deep(&v, what) > TOUCH) {
        return Err("le vide de la mezzanine est là");
    }
    Ok(())
}

/// Half of how wide one flight is.
fn half(s: &Stair) -> f64 {
    if s.ladder { ladder::WIDE * 0.5 } else { f64::from(s.wide) * 0.5 }
}

/// The way up along the middle of the flights, from the first step to the floor above: where, and
/// how high.
pub fn way(s: &Stair, rise: i32) -> Vec<[f64; 3]> {
    let [w, l] = s.size(rise).map(|v| f64::from(v) * 0.5);
    let n = Stair::steps(rise);
    let half = half(s);
    let high = f64::from(rise);
    let turn = high * f64::from(n - n / 2) / f64::from(n);
    let points = match s.flight {
        _ if s.ladder => vec![[0.0, ladder::FOOT, 0.0], [0.0, l, high]],
        Flight::Straight => vec![[0.0, -l, 0.0], [0.0, l, high]],
        Flight::Quarter => vec![[w - half, -l, 0.0], [w - half, l - 2.0 * half, turn], [w - half, l - half, turn], [w - 2.0 * half, l - half, turn], [-w, l - half, high]],
        Flight::Half => {
            let (top, end) = (l - 2.0 * half, l - 2.0 * half - f64::from(n / 2 * TREAD));
            vec![[w - half, -l, 0.0], [w - half, top, turn], [w - half, l - half, turn], [half - w, l - half, turn], [half - w, top, turn], [half - w, end, high]]
        }
    };
    let own = |q: [f64; 3]| {
        let c = geo::add(p(s.at), geo::turned([q[0], q[1]], f64::from(s.turn)));
        [c[0], c[1], q[2]]
    };
    points.into_iter().map(own).collect()
}

/// How far along the ray stairs are, each flight in a few blocks as high as its steps.
pub fn hit(s: &Stair, rise: i32, ray: &Ray) -> Option<f64> {
    const BLOCKS: usize = 6;
    let half = half(s);
    let way = way(s, rise);
    let blocks = way.windows(2).flat_map(|w| {
        let (a, b) = (w[0], w[1]);
        let n = if a[2] == b[2] { 1 } else { BLOCKS };
        (0..n).map(move |i| {
            let at = |k: usize| k as f64 / n as f64;
            let q = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            (q(at(i)), q(at(i + 1)), a[2] + (b[2] - a[2]) * at(i + 1))
        })
    });
    let one = |(a, b, high): (P, P, f64)| {
        let u = geo::unit(geo::sub(b, a));
        let turn = |v: P| [geo::dot(v, u), geo::cross(u, v)];
        let (from, way) = (turn(geo::sub([ray.from[0], ray.from[1]], a)), turn([ray.way[0], ray.way[1]]));
        let own = Ray { from: [from[0], from[1], ray.from[2]], way: [way[0], way[1], ray.way[2]] };
        own.enters([0.0, -half, 0.0], [geo::far(a, b), half, high]).map(|h| h.0)
    };
    blocks.filter_map(one).min_by(f64::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_up_stays_in_the_rectangle_and_the_pointer_finds_the_steps() {
        for (flight, turn, ladder) in [(Flight::Straight, 0, false), (Flight::Quarter, 0, false), (Flight::Half, 0, false), (Flight::Quarter, 90, false), (Flight::Half, 215, false), (Flight::Straight, 40, true)] {
            let s = Stair { at: [100, -50], turn, flight, wide: 100, finish: 0, ladder };
            let up = way(&s, 305);
            let box_ = s.corners(305);
            for q in &up {
                let mut ring = (0..4).map(|i| geo::along(box_[i], box_[(i + 1) % 4], [q[0], q[1]]).1);
                assert!(ring.all(|off| off > -0.01), "{flight:?} {turn}: {q:?} is out of {box_:?}");
            }
            assert!(up[0][2] == 0.0 && up.last().unwrap()[2] == 305.0 && up.windows(2).all(|w| w[0][2] <= w[1][2]));
            // Straight down on the first step, and on the last.
            let down = |q: P| Ray { from: [q[0], q[1], 1_000.0], way: [0.0, 0.0, -1.0] };
            let near = |a: [f64; 3], b: [f64; 3]| [a[0] + (b[0] - a[0]) * 0.02, a[1] + (b[1] - a[1]) * 0.02];
            let n = up.len();
            let (first, last) = (hit(&s, 305, &down(near(up[0], up[1]))).unwrap(), hit(&s, 305, &down(near(up[n - 1], up[n - 2]))).unwrap());
            assert!(first > 900.0 && (last - 695.0).abs() < 1.0, "{flight:?}: {first} {last}");
            assert!(hit(&s, 305, &down([900.0, 0.0])).is_none());
        }
    }
}
