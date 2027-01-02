//! A mezzanine, or a whole storey, with its way up: one action of the player's. The stairs or the
//! ladder find their place by themselves, and when they have none the house stays as it is.

use super::body::{Sizes, lights};
use super::closed::{Closed, closed};
use super::geo::{self, P, p};
use super::graph::{self, Why, ends};
use super::reach::Ground;
use super::{Editor, Thing, hollows, place, stairs, storeys};
use crate::catalogue::{self, Place};
use crate::hollow::{Hollow, Layer, holds};
use crate::ladder;
use crate::plan::{Flight, Hole, MOST_STAIRS, Plan, Stair};

pub const NO_ROOM: Why = "aucun escalier ne tient ici : essaie l'échelle";
pub const NO_LADDER: Why = "pas assez de place ici, même pour une échelle";
pub const SMALL: Why = "cette pièce est trop petite pour une mezzanine";
const CLOSED: Why = "ferme d'abord une pièce au dernier étage";

/// How much of the room the floor of a mezzanine is over, the best first.
const PARTS: [f64; 3] = [0.5, 0.4, 0.6];
/// The least a mezzanine and what is left open are deep.
const DEEP: f64 = 110.0;
const OPEN: f64 = 80.0;
/// What a passage must have on each side of its middle, then what it has at worst.
const PASSAGES: [f64; 2] = [45.0, 32.0];
/// Of how many places it is asked whether one gets there, for each cut and each passage.
const TRIED: usize = 14;
/// How many rooms are looked at when none is chosen.
const ROOMS: usize = 4;
/// What stays free before a door, and around where one comes in.
const BEFORE_DOOR: f64 = 90.0;
const AROUND: f64 = 60.0;
/// From the edge of a flight to where one stands before or after it.
const STANDS: f64 = 50.0;
/// Of the mezzanine, how much one must get to.
const REACHED: f64 = 0.7;

/// What is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wanted {
    pub ladder: bool,
    pub mezzanine: bool,
}

/// A way that stands for a ladder or for stairs, and how little it is liked there.
struct Try {
    stair: Stair,
    cost: f64,
}

/// The inner faces of a room's walls, its points turning left.
fn inner(floor: &Plan, room: &Closed) -> Vec<P> {
    // What goes out and comes back is a wall that ends in the room.
    let mut ring: Vec<([i32; 2], f64)> = room.outline.iter().zip(&room.sides).map(|(q, s)| (*q, f64::from(floor.walls[s.0].thick) * 0.5)).collect();
    while let Some(i) = (0..ring.len()).find(|&i| ring.len() > 3 && ring[i].0 == ring[(i + 2) % ring.len()].0) {
        let n = ring.len();
        let (a, b) = (i, (i + 1) % n);
        ring[a].1 = ring[(i + 2) % n].1;
        let c = (i + 2) % n;
        let mut gone = [b, c];
        gone.sort_unstable();
        ring.remove(gone[1]);
        ring.remove(gone[0]);
    }
    let n = ring.len();
    let way = |i: usize| geo::unit(geo::sub(p(ring[(i + 1) % n].0), p(ring[i].0)));
    let mut out: Vec<P> = Vec::with_capacity(n);
    for i in 0..n {
        let k = (i + n - 1) % n;
        let (u, v, q) = (way(k), way(i), p(ring[i].0));
        // Half a centimetre more, for the whole ones it is rounded to.
        let (a, b) = (ring[k].1 + 0.5, ring[i].1 + 0.5);
        let (from, to) = (geo::add(q, geo::mul(geo::left(u), a)), geo::add(q, geo::mul(geo::left(v), b)));
        if geo::cross(u, v).abs() < 0.05 {
            // Level with each other: a corner only where one is thicker.
            if (a - b).abs() > 1.0 {
                out.extend([from, to]);
            }
            continue;
        }
        out.extend(geo::meet(from, u, to, v));
    }
    out
}

/// What of an outline is further along `u` than `at`.
fn beyond(ring: &[P], u: P, at: f64) -> Vec<P> {
    let n = ring.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let (s, t) = (geo::dot(a, u) - at, geo::dot(b, u) - at);
        if s >= 0.0 {
            out.push(a);
        }
        if (s >= 0.0) != (t >= 0.0) {
            out.push(geo::add(a, geo::mul(geo::sub(b, a), s / (s - t))));
        }
    }
    out
}

/// A part of a room that is open to the storey above, along the line `u` at `at`.
struct Cut {
    void: Hollow,
    /// From the mezzanine to what is open, and where its edge is along that way.
    u: P,
    at: f64,
}

/// Those of a room, the best first. `from`: where one comes from on that floor.
fn cuts(floor: &Plan, room: &Closed, ring: &[P], from: P) -> Vec<Cut> {
    let n = ring.len();
    let Some(u) = (0..n).map(|i| geo::sub(ring[(i + 1) % n], ring[i])).max_by(|a, b| geo::len(*a).total_cmp(&geo::len(*b))).map(geo::unit) else { return Vec::new() };
    let span = |u: P| ring.iter().map(|q| geo::dot(*q, u)).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)));
    let long = |u: P| span(u).1 - span(u).0;
    let mut ways = [u, geo::left(u)];
    if long(ways[1]) > long(ways[0]) + 1.0 {
        ways.swap(0, 1);
    }
    let mut all = Vec::new();
    for u in ways {
        let (a, b) = span(u);
        // What is open is where one comes from, the mezzanine at the other end.
        let u = if geo::dot(from, u) < (a + b) * 0.5 { geo::mul(u, -1.0) } else { u };
        for u in [u, geo::mul(u, -1.0)] {
            let (a, b) = span(u);
            for part in PARTS {
                let at = (a + (b - a) * part).round();
                if at - a < DEEP || b - at < OPEN {
                    continue;
                }
                let mut points: Vec<[i32; 2]> = beyond(ring, u, at).into_iter().map(geo::whole).collect();
                points.dedup();
                if points.len() > 1 && points[0] == points[points.len() - 1] {
                    points.pop();
                }
                let void = Hollow { points, ..Default::default() };
                let island = room.holes.iter().flatten().any(|q| holds(&void.outline(), p(*q)));
                let passes = void.check().is_ok() && !island && !floor.walls.iter().any(|w| void.pieces().iter().any(|v| geo::deep(v, &place::foot(w)) > 2.0));
                if passes {
                    all.push(Cut { void, u, at });
                }
            }
        }
    }
    all
}

/// The forms of a way up, and how little each is liked.
fn forms(ladder: bool) -> Vec<(Stair, f64)> {
    let of = |flight, wide, ladder| Stair { at: [0; 2], turn: 0, flight, wide, finish: if ladder { stairs::WOOD } else { graph::BARE_FLOOR }, ladder };
    if ladder {
        return vec![(of(Flight::Straight, 80, true), 0.0)];
    }
    let all = [(Flight::Straight, 0.0), (Flight::Quarter, 15.0), (Flight::Half, 20.0)];
    [(100, 0.0), (80, 25.0)].into_iter().flat_map(|(wide, less)| all.map(|(f, cost)| (of(f, wide, false), cost + less))).collect()
}

/// Where one stands before the first step, and the line of the last one: its middle, and which way
/// one goes on.
fn feet(s: &Stair, rise: i32) -> (P, P, P) {
    let way = stairs::way(s, rise);
    let flat = |i: usize| [way[i][0], way[i][1]];
    let n = way.len();
    let (first, out) = (geo::unit(geo::sub(flat(0), flat(1))), geo::unit(geo::sub(flat(n - 1), flat(n - 2))));
    if s.ladder {
        let out = geo::turned([0.0, 1.0], f64::from(s.turn));
        return (ladder::at(s, [0.0, -ladder::BEFORE]), flat(n - 1), out);
    }
    (geo::add(flat(0), geo::mul(first, STANDS)), flat(n - 1), out)
}

/// What is known of the last storey, for all the places that are tried.
struct Site<'a> {
    /// The house with its new storey, whole.
    house: &'a Plan,
    /// The last storey it had, and where that is.
    floor: &'a Plan,
    n: usize,
    /// The walls of the new one, and its floor as one goes about it.
    upper: Vec<[P; 4]>,
    over: Ground,
    sizes: &'a Sizes,
    rise: i32,
    /// Where no way up can stand: walls, other stairs, furniture, before the doors, around what one
    /// comes by.
    taken: Vec<Vec<P>>,
    /// Windows, which one would rather not hide.
    windows: Vec<[P; 2]>,
    /// Where one comes from on it.
    from: P,
    /// For each passage: the floor as it is, and all one gets to on it.
    grounds: Vec<(Ground, Option<Vec<bool>>)>,
}

impl<'a> Site<'a> {
    fn new(house: &'a Plan, floor: &'a Plan, rooms: &'a [Closed], sizes: &'a Sizes) -> Site<'a> {
        let n = house.storeys() - 2;
        let below = n.checked_sub(1).and_then(|b| house.storey(b));
        let comes: Vec<P> = below.iter().flat_map(|b| b.stairs.iter().map(|s| landing(s, stairs::rise(b)))).collect();
        let from = if n == 0 { p(house.entry) } else { comes.first().copied().unwrap_or([0.0; 2]) };
        let square = |q: P, by: f64| vec![[q[0] - by, q[1] - by], [q[0] + by, q[1] - by], [q[0] + by, q[1] + by], [q[0] - by, q[1] + by]];
        let mut taken: Vec<Vec<P>> = floor.walls.iter().map(|w| place::foot(w).to_vec()).collect();
        let rise = stairs::rise(floor);
        taken.extend(floor.stairs.iter().map(|s| s.corners(rise).to_vec()));
        taken.extend(floor.stairs.iter().map(|s| square(feet(s, rise).0, 45.0)));
        taken.extend(house.wells(n).iter().map(|w| w.to_vec()));
        taken.extend(floor.voids.iter().flat_map(Hollow::pieces));
        let stands = |i: &&crate::plan::Item| catalogue::find(i.model).is_none_or(|o| matches!(o.place, Place::Floor | Place::Small));
        taken.extend(floor.items.iter().filter(stands).map(|i| sizes.body(i).corners().to_vec()));
        taken.extend(floor.stashes.iter().map(|s| square(p(s.at), 45.0)));
        taken.extend(comes.iter().chain((n == 0).then_some(&from)).map(|q| square(*q, AROUND)));
        let mut windows = Vec::new();
        for o in &floor.openings {
            let Some(w) = floor.walls.get(o.wall) else { continue };
            let (a, b) = ends(w);
            let u = geo::unit(geo::sub(b, a));
            let [from, to] = [-1.0, 1.0].map(|k| geo::add(a, geo::mul(u, f64::from(o.at) + k * f64::from(o.wide) * 0.5)));
            if o.kind == Hole::Window {
                windows.push([from, to]);
            } else {
                let off = geo::mul(geo::left(u), f64::from(w.thick) * 0.5 + BEFORE_DOOR);
                taken.push(vec![geo::sub(from, off), geo::sub(to, off), geo::add(to, off), geo::add(from, off)]);
            }
        }
        let grounds = PASSAGES.map(|half| {
            let mut g = Ground::new(floor, half);
            house.wells(n).iter().for_each(|w| g.close(w));
            floor.voids.iter().flat_map(Hollow::pieces).for_each(|v| g.close(&v));
            floor.stairs.iter().for_each(|s| g.close(&s.corners(rise)));
            g.furnish(floor, sizes);
            g.only(|q| rooms.iter().any(|c| c.has(q)) || floor.walls.iter().any(|w| geo::away(p(w.a), p(w.b), q) <= f64::from(w.thick) * 0.5 + 1.0));
            let seen = g.at(from, 80.0).map(|c| g.from(c));
            (g, seen)
        });
        let upper = house.above[n].walls.iter().map(place::foot).collect();
        let over = house.storey(n + 1).map_or_else(|| grounds[1].0.clone(), |above| {
            let rooms = closed(&above.walls);
            let mut g = Ground::new(&above, PASSAGES[1]);
            g.only(|q| rooms.iter().any(|c| c.has(q)));
            g
        });
        Site { house, floor, n, upper, over, sizes, rise, taken, windows, from, grounds: grounds.into() }
    }

    /// Where stairs or a ladder can stand in a room so that one comes out past the edge of a cut.
    fn tries(&self, room: &Closed, ring: &[P], cut: Option<&Cut>, ladder: bool) -> Vec<Try> {
        let n = ring.len();
        let u = match cut {
            Some(c) => c.u,
            None => geo::unit((0..n).map(|i| geo::sub(ring[(i + 1) % n], ring[i])).max_by(|a, b| geo::len(*a).total_cmp(&geo::len(*b))).unwrap_or([1.0, 0.0])),
        };
        let v = geo::left(u);
        let own = |q: P| [geo::dot(q, u), geo::dot(q, v)];
        let corners: Vec<P> = ring.iter().map(|q| own(*q)).collect();
        let span = [0, 1].map(|k| corners.iter().map(|c| c[k]).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v))));
        let void = cut.map(|c| (c.void.pieces(), c.void.outline()));
        // The angle of `u`, as a stair's turn has it: at 0 one goes up to the north.
        let base = (-u[0]).atan2(u[1]).to_degrees();
        let mut all: Vec<Try> = Vec::new();
        for (form, liked) in forms(ladder) {
            let size = form.size(self.rise).map(f64::from);
            for quarter in 0..4 {
                let turn = geo::round_turn(base + 90.0 * f64::from(quarter)).round() as i32;
                // Half of what it takes along `u` and along `v`.
                let half = if quarter % 2 == 0 { [size[1] * 0.5, size[0] * 0.5] } else { [size[0] * 0.5, size[1] * 0.5] };
                let flush = |k: usize| {
                    let mut at: Vec<f64> = corners.iter().flat_map(|c| [c[k] + half[k], c[k] - half[k]]).collect();
                    if let (0, Some(c)) = (k, cut) {
                        // On a slant whole centimetres leave a crack between the two: a little over it.
                        let over = if u[0].abs().min(u[1].abs()) > 1e-6 { 1.5 } else { 0.0 };
                        at.extend([c.at + half[0] - over, c.at - half[0]]);
                    }
                    at.sort_by(f64::total_cmp);
                    at.dedup_by(|a, b| (*a - *b).abs() < 1.0);
                    at.retain(|v| *v - half[k] > span[k].0 - 1.0 && *v + half[k] < span[k].1 + 1.0);
                    at
                };
                let steps = |k: usize, by: f64| {
                    let (from, to) = (span[k].0 + half[k], span[k].1 - half[k]);
                    (0..).map(move |i| from + f64::from(i) * by).take_while(move |v| *v <= to)
                };
                let (fx, fy) = (flush(0), flush(1));
                let places = fx.iter().flat_map(|x| steps(1, 25.0).chain(fy.iter().copied()).map(move |y| [*x, y])).chain(fy.iter().flat_map(|y| steps(0, 25.0).map(move |x| [x, *y])));
                // Away from the walls too, when furniture is against them.
                let places = places.chain(steps(0, 50.0).flat_map(|x| steps(1, 50.0).map(move |y| [x, y])));
                for q in places {
                    let at = geo::whole(geo::add(geo::mul(u, q[0]), geo::mul(v, q[1])));
                    let stair = Stair { at, turn, ..form };
                    if let Some(cost) = self.cost(room, ring, &stair, void.as_ref(), cut) {
                        all.push(Try { stair, cost: cost + liked });
                    }
                }
            }
        }
        all.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        all
    }

    /// How little those stairs are liked there; nothing when they cannot be.
    fn cost(&self, room: &Closed, ring: &[P], s: &Stair, void: Option<&(Vec<Vec<P>>, Vec<P>)>, cut: Option<&Cut>) -> Option<f64> {
        if !room.has(p(s.at)) {
            return None;
        }
        let (foot, top, out) = feet(s, self.rise);
        let off = stairs::off(s, self.rise);
        if !room.has(foot) || !room.has(off) && void.is_some() {
            return None;
        }
        if let Some((_, ring)) = void {
            // One comes out on the mezzanine.
            if holds(ring, off) || holds(ring, geo::add(top, geo::mul(out, STANDS))) {
                return None;
            }
        }
        let own = s.corners(self.rise);
        let meets = |w: &[P]| geo::deep(&own, w) > 2.0;
        if self.taken.iter().any(|t| meets(t)) || self.upper.iter().any(|w| meets(w)) {
            return None;
        }
        if s.ladder {
            let lands = ladder::landing(s);
            if self.upper.iter().any(|w| geo::deep(&lands, w) > 2.0) {
                return None;
            }
        }
        // There is room to stand before it, and once up.
        self.grounds[1].0.at(foot, 15.0)?;
        self.over.at(landing(s, self.rise), 15.0)?;
        // One hand at least on a wall, and nothing taken of the mezzanine.
        let n = ring.len();
        let touches = (0..4).filter(|i| {
            let m = geo::mul(geo::add(own[*i], own[(*i + 1) % 4]), 0.5);
            (0..n).any(|k| geo::away(ring[k], ring[(k + 1) % n], m) < 4.0)
        });
        let mut cost = [55.0, 10.0, 0.0][touches.count().min(2)];
        if let Some(c) = cut {
            let on = own.iter().map(|q| geo::dot(*q, c.u)).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)));
            let size = s.size(self.rise);
            let lost = ((c.at - on.0) / (on.1 - on.0)).clamp(0.0, 1.0) * f64::from(size[0] * size[1]) * 1e-4;
            cost += lost * 60.0;
            // Straight on to it from the edge.
            cost += if (geo::dot(top, c.u) - c.at).abs() < 4.0 && geo::dot(out, c.u) < -0.9 { 0.0 } else { 15.0 };
        }
        let m = p(s.at);
        let hides = self.windows.iter().filter(|w| {
            let middle = geo::mul(geo::add(w[0], w[1]), 0.5);
            own.iter().chain([&m]).any(|q| geo::far(*q, middle) < 60.0) || (0..4).any(|i| geo::away(own[i], own[(i + 1) % 4], middle) < 25.0)
        });
        cost += hides.count() as f64 * 50.0;
        // Of two as good, the one whose foot one comes to sooner.
        Some(cost + geo::far(foot, self.from) * 0.01)
    }

    /// The house with that way up, or those it had, and that cut; whether one gets up there and to
    /// most of what is there.
    fn whole(&self, room: &Closed, stair: Option<Stair>, cut: Option<&Cut>, passage: usize) -> Option<Plan> {
        let mut below = self.floor.clone();
        below.stairs.extend(stair);
        let ways: Vec<&Stair> = stair.as_ref().map_or_else(|| below.stairs.iter().collect(), |s| vec![s]);
        let (ground, seen) = &self.grounds[passage];
        // On the floor below: to its foot, and no less far than before.
        let mut g = ground.clone();
        if let Some(s) = &stair {
            g.close(&solid(s, self.rise));
        }
        // A room with no door yet is gone about by itself.
        let inside = |seen: &Vec<bool>| (0..seen.len()).any(|c| seen[c] && room.has(ground.place(c)));
        let alone = !seen.as_ref().is_some_and(inside);
        let now = ways.iter().find_map(|s| {
            let foot = g.at(feet(s, self.rise).0, 15.0)?;
            let now = g.from(foot);
            (alone || seen.as_ref().is_some_and(|s| s[foot]) && g.at(self.from, 80.0).is_some_and(|c| now[c])).then_some(now)
        })?;
        if let (Some(s), Some(seen), false) = (&stair, seen, alone) {
            let by = self.grounds[passage].0.near(&solid(s, self.rise), PASSAGES[passage] + 15.0);
            let mut lost = (0..seen.len()).filter(|c| seen[*c] && !now[*c]).collect::<Vec<_>>();
            lost.retain(|c| !by.contains(c));
            if lost.len() > 20 {
                return None;
            }
        }
        let mut house = self.house.clone();
        let mut above = house.storey(self.n + 1)?;
        above.voids.extend(cut.map(|c| c.void.clone()));
        lift(&mut below, &mut above, self.rise);
        house.put(self.n, below);
        house.put(self.n + 1, above);
        // And above.
        let above = house.storey(self.n + 1)?;
        let rooms = closed(&above.walls);
        let mut g = Ground::new(&above, PASSAGES[passage]);
        house.wells(self.n + 1).iter().for_each(|w| g.close(w));
        above.voids.iter().flat_map(Hollow::pieces).for_each(|v| g.close(&v));
        g.only(|q| rooms.iter().any(|c| c.has(q)));
        let of_room = |c: &usize| !g.shut[*c] && room.has(g.place(*c));
        let all = (0..g.cells()).filter(of_room).count();
        let lands = |s: &Stair| g.at(landing(s, self.rise), 20.0).map(|c| g.from(c));
        let most = ways_of(&house, self.n, stair).iter().filter_map(lands).map(|seen| (0..g.cells()).filter(|c| seen[*c] && of_room(c)).count()).max()?;
        let part = if cut.is_some() { REACHED } else { 0.5 };
        (all >= 8 && most as f64 >= all as f64 * part).then_some(())?;
        house.check().ok()?;
        stairs::fit(&house).ok()?;
        hollows::fit(&house, self.sizes).ok()?;
        Some(house)
    }

    /// The best there is in a room.
    fn best(&self, room: &Closed, wanted: Wanted) -> Result<Plan, Why> {
        let none = if wanted.ladder { NO_LADDER } else { NO_ROOM };
        let ring = inner(self.floor, room);
        let cuts: Vec<Option<Cut>> = if wanted.mezzanine { cuts(self.floor, room, &ring, self.from).into_iter().map(Some).collect() } else { vec![None] };
        if cuts.is_empty() {
            return Err(SMALL);
        }
        let more = self.floor.stairs.len() < MOST_STAIRS;
        let had = self.floor.stairs.iter().any(|s| s.ladder == wanted.ladder);
        for passage in 0..PASSAGES.len() {
            for cut in &cuts {
                // Those there are do, when they are of the kind that is wanted.
                if let Some(house) = had.then(|| self.whole(room, None, cut.as_ref(), passage)).flatten() {
                    return Ok(house);
                }
                let mut failed: Vec<Stair> = Vec::new();
                for t in if more { self.tries(room, &ring, cut.as_ref(), wanted.ladder) } else { Vec::new() } {
                    let like = |s: &Stair| s.flight == t.stair.flight && s.turn == t.stair.turn && s.wide == t.stair.wide && geo::far(p(s.at), p(t.stair.at)) < 45.0;
                    if failed.len() >= TRIED {
                        break;
                    }
                    if failed.iter().any(like) {
                        continue;
                    }
                    if let Some(house) = self.whole(room, Some(t.stair), cut.as_ref(), passage) {
                        return Ok(house);
                    }
                    failed.push(t.stair);
                }
            }
        }
        Err(none)
    }
}

/// The new way up, or those there were.
fn ways_of(house: &Plan, n: usize, stair: Option<Stair>) -> Vec<Stair> {
    match stair {
        Some(s) => vec![s],
        None => if n == 0 { house.stairs.clone() } else { house.above[n - 1].stairs.clone() },
    }
}

/// What of stairs one walks into: all of them, but a ladder is less than the room it takes.
fn solid(s: &Stair, rise: i32) -> Vec<P> {
    if !s.ladder {
        return s.corners(rise).to_vec();
    }
    let half = ladder::WIDE * 0.5;
    [[-half, ladder::FOOT - 5.0], [half, ladder::FOOT - 5.0], [half, ladder::TOP + 5.0], [-half, ladder::TOP + 5.0]].map(|q| ladder::at(s, q)).to_vec()
}

/// Where one stands once up.
fn landing(s: &Stair, rise: i32) -> P {
    let (_, top, out) = feet(s, rise);
    geo::add(top, geo::mul(out, STANDS))
}

/// What hangs from a ceiling that is no longer there hangs from the next one, with its light; what
/// was cut in that ceiling goes.
fn lift(below: &mut Plan, above: &mut Plan, rise: i32) {
    let open: Vec<Vec<P>> = above.voids.iter().flat_map(Hollow::pieces).chain(below.stairs.iter().map(|s| s.corners(rise).to_vec())).collect();
    let over = |q: P| open.iter().any(|o| holds(o, q));
    let by = above.height - below.height;
    let (gone, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut below.items).into_iter().partition(|i| {
        let hangs = catalogue::find(i.model).is_some_and(|o| o.place == Place::Ceiling);
        hangs && over([f64::from(i.at[0]), f64::from(i.at[1])])
    });
    below.items = stay;
    let (lit, other): (Vec<_>, Vec<_>) = std::mem::take(&mut below.lights).into_iter().partition(|l| {
        gone.iter().any(|i| lights(i, l)) || below.height - l.at[2] < 40 && over([f64::from(l.at[0]), f64::from(l.at[1])])
    });
    below.lights = other;
    above.items.extend(gone.into_iter().map(|i| crate::plan::Item { at: [i.at[0], i.at[1], (i.at[2] + by).clamp(0, above.height)], ..i }));
    above.lights.extend(lit.into_iter().map(|l| crate::plan::Light { at: [l.at[0], l.at[1], (l.at[2] + by).clamp(0, above.height)], ..l }));
    below.ceilings.retain(|c| !c.pieces().iter().any(|a| open.iter().any(|o| geo::deep(a, o) > 2.0)));
}

/// The house with a storey more, whole or a mezzanine, and the way up to it. `room`: the one it is
/// asked for, else the largest it can be in.
pub fn raised(house: &Plan, sizes: &Sizes, room: Option<usize>, wanted: Wanted) -> Result<Plan, Why> {
    let n = house.storeys() - 1;
    let floor = house.storey(n).ok_or(CLOSED)?;
    let rooms = closed(&floor.walls);
    if rooms.is_empty() {
        return Err(CLOSED);
    }
    let new = storeys::one_more(house).ok_or(CLOSED)?;
    let floor = new.storey(n).unwrap_or(floor);
    let site = Site::new(&new, &floor, &rooms, sizes);
    let order: Vec<usize> = match room.filter(|r| *r < rooms.len()) {
        Some(r) => vec![r],
        None => {
            let mut all: Vec<usize> = (0..rooms.len()).collect();
            all.sort_by(|a, b| rooms[*b].area.total_cmp(&rooms[*a].area));
            all.truncate(ROOMS);
            all
        }
    };
    let mut why = None;
    for r in order {
        match site.best(&rooms[r], wanted) {
            Ok(house) => return Ok(house),
            Err(w) => why = why.or(Some(w)),
        }
    }
    Err(why.unwrap_or(CLOSED))
}

impl Editor {
    /// One storey more with its way up, in one step back; the edge of a mezzanine is selected, to
    /// be pulled.
    pub(super) fn add_with(&mut self, ladder: bool, mezzanine: bool) {
        let n = self.house.storeys();
        let room = match self.chosen {
            Some(Thing::Room(r)) if self.at == n - 1 => Some(r),
            _ => None,
        };
        self.drop_hold();
        if let Some(why) = Self::no_storey(&self.house).filter(|w| *w != storeys::NO_STAIRS) {
            self.refused = Some(why.into());
            return;
        }
        match raised(&self.house, &self.sizes, room, Wanted { ladder, mezzanine }) {
            Err(why) => self.refused = Some(why.into()),
            Ok(house) => {
                self.take(super::Tool::Select);
                self.keep_house(house, n, n);
                if mezzanine && !self.plan.voids.is_empty() {
                    self.chosen = Some(Thing::Hollow { layer: Layer::Void, index: 0 });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
