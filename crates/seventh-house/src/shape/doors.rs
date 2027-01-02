//! The doors between two rooms that one opens and closes: their leaves as models of their own, each
//! turned around its hinge, and the walls without them.
//!
//! A model is drawn from its hinge, along x and up, so the doors of one look and size share one
//! whichever way they swing. A door goes by its number: its place among the openings of the whole
//! plan, those of a storey after those under it.

use std::f64::consts::FRAC_PI_2;

use super::*;

/// From the hinge to the leaf, and from its foot to the sill: the frame is there.
const GAP: f64 = 2.0;
const FOOT: f64 = 0.5;
/// Half as thick as what one bumps into.
const HALF_THICK: f32 = 0.02;
/// The way a leaf goes, closed, is this far inside the face of the wall. Open, it then stands just
/// where the walls' own are drawn ([`standing`]).
const INSIDE: f64 = 0.2;
/// A narrower leaf is left as it is drawn.
const LEAST: f64 = 25.0;

/// One leaf of a door.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leaf {
    pub door: u16,
    pub storey: usize,
    /// Metres from the plan's middle: where it turns, at the height of its foot.
    pub hinge: [f32; 3],
    /// The way it goes from there when it is closed, in radians to the left from x.
    pub shut: f32,
    /// How much it turns to stand open: a quarter, to the left or to the right.
    pub turns: f32,
    /// From the hinge to its free edge, and how high it is.
    pub reach: f32,
    pub tall: f32,
    /// The door is closed when one comes in.
    pub starts_shut: bool,
    /// Which of [`Hung::models`] it is, and its handle's with how far from the hinge that one is.
    pub model: usize,
    pub handle: Option<(usize, f32)>,
}

impl Leaf {
    /// The way it goes when it is open by so much, from 0 to 1.
    pub fn way(&self, open: f32) -> f32 {
        self.shut + self.turns * open
    }

    /// A point of it, so far from its hinge.
    pub fn at(&self, open: f32, far: f32) -> [f32; 3] {
        let (sin, cos) = self.way(open).sin_cos();
        [self.hinge[0] + cos * far, self.hinge[1] + sin * far, self.hinge[2]]
    }
}

/// The leaves that are not in the walls.
#[derive(Debug, Clone, Default)]
pub struct Hung {
    /// Each around its hinge. What one bumps into is with the leaf, not with the handle.
    pub models: Vec<Part>,
    pub leaves: Vec<Leaf>,
    /// How many doors stand open in the walls for want of models.
    pub drawn: usize,
}

/// A leaf as it is drawn: two that are the same are one model. Tenths of a centimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Look {
    style: u8,
    finish: u8,
    wide: i64,
    tall: i64,
}

struct Found {
    look: Look,
    leaf: Leaf,
}

/// The numbers of the doors one can open and close.
pub fn numbers(plan: &Plan) -> Vec<u16> {
    let mut all: Vec<u16> = found(plan).iter().map(|f| f.leaf.door).collect();
    all.dedup();
    all
}

/// The same as [`build`] with the doors on their hinges, of `most` models at the most: first those
/// that serve the most doors. The others stand open in the walls, as before.
pub fn build_hung(plan: &Plan, most: usize) -> (Shape, Hung) {
    let mut all = found(plan);
    let mut looks: Vec<(Look, usize)> = Vec::new();
    for f in &all {
        match looks.iter_mut().find(|l| l.0 == f.look) {
            Some(l) => l.1 += 1,
            None => looks.push((f.look, 1)),
        }
    }
    looks.sort_by_key(|l| std::cmp::Reverse(l.1));
    let mut hung = Hung::default();
    let mut models: Vec<(Look, usize, bool)> = Vec::new();
    let mut handle = None;
    for (look, _) in looks {
        let (leaf, grip) = drawn(look);
        let more = 1 + usize::from(grip.is_some() && handle.is_none());
        if hung.models.len() + more > most {
            continue;
        }
        models.push((look, hung.models.len(), grip.is_some()));
        hung.models.push(leaf);
        if let Some(grip) = grip.filter(|_| handle.is_none()) {
            handle = Some(hung.models.len());
            hung.models.push(grip);
        }
    }
    let doors = count(&all);
    all.retain_mut(|f| {
        let Some((_, model, grips)) = models.iter().find(|m| m.0 == f.look) else { return false };
        f.leaf.model = *model;
        f.leaf.handle = handle.filter(|_| *grips).map(|h| (h, f.leaf.reach));
        true
    });
    hung.drawn = doors - count(&all);
    hung.leaves = all.into_iter().map(|f| f.leaf).collect();
    let openings = plan.openings.len() + plan.above.iter().map(|s| s.openings.len()).sum::<usize>();
    let mut apart = vec![false; openings];
    hung.leaves.iter().for_each(|l| apart[usize::from(l.door)] = true);
    (made(plan, None, &[], false, false, &apart), hung)
}

/// Both leaves of a door are of one look, and one after the other.
fn count(all: &[Found]) -> usize {
    (0..all.len()).filter(|&i| i == 0 || all[i - 1].leaf.door != all[i].leaf.door).count()
}

/// Every leaf that has a whole frame between two rooms to close.
fn found(plan: &Plan) -> Vec<Found> {
    let mut out = Vec::new();
    let mut first = 0;
    for n in 0..plan.storeys() {
        let Some(storey) = plan.storey(n) else { break };
        let more = storey.openings.len();
        if storey.openings.iter().any(|o| o.kind == Hole::Door && o.swing.is_some()) {
            on_storey(&Level::of(storey, f64::from(plan.base(n))), n, first, &mut out);
        }
        first += more;
    }
    out.sort_by_key(|f| f.leaf.door);
    out
}

fn on_storey(l: &Level, storey: usize, first: usize, out: &mut Vec<Found>) {
    let g = &l.rooms.graph;
    for (i, wall) in l.plan.walls.iter().enumerate() {
        let [a, z] = g.ends[i];
        let d = rooms::unit(sub(z, a));
        let doors = (0..l.plan.openings.len()).filter(|&k| l.plan.openings[k].wall == i && l.plan.openings[k].kind == Hole::Door);
        for k in doors {
            let o = &l.plan.openings[k];
            let Some(swing) = o.swing else { continue };
            let mut cuts = g.of_wall[i].iter().flat_map(|&(e, back)| l.cuts[e].iter().filter(|c| c.opening == k).map(move |c| (e, back, c)));
            // Where another wall cuts it in two there is no frame to close.
            let (Some((e, back, c)), None) = (cuts.next(), cuts.next()) else { continue };
            if !l.inner[e] || c.to - c.from < f64::from(o.wide) * 0.6 {
                continue;
            }
            let n = sub(g.nodes[g.edges[e].a], a);
            let start = n[0] * d[0] + n[1] * d[1];
            let (from, to) = if back { (start - c.to, start - c.from) } else { (start + c.from, start + c.to) };
            let (style, two) = single(o.style);
            let whole = to - from - 2.0 * GAP;
            let wide = if two { whole * 0.5 } else { whole };
            let tall = c.top - 2.0 - c.sill - FOOT;
            if wide < LEAST || tall < LEAST {
                continue;
            }
            let side = if swing & 2 == 0 { left(d) } else { [d[1], -d[0]] };
            let off = f64::from(wall.thick) * 0.5 - INSIDE;
            let tenths = |v: f64| (v * 10.0).floor() as i64;
            let look = Look { style, finish: o.leaf.unwrap_or(LEAF), wide: tenths(wide + 1e-6), tall: tenths(tall + 1e-6) };
            let mut one = |t: f64, way: P2| {
                let at = along(along(a, d, t), side, off);
                let hinge = up(at, l.base + c.sill + FOOT).map(|v| (v * 0.01) as f32);
                let turns = if rooms::cross(way, side) > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 } as f32;
                let leaf = Leaf {
                    door: (first + k) as u16,
                    storey,
                    hinge,
                    shut: way[1].atan2(way[0]) as f32,
                    turns,
                    reach: ((GAP + look.wide as f64 * 0.1) * 0.01) as f32,
                    tall: (look.tall as f64 * 0.001) as f32,
                    starts_shut: o.shut,
                    model: 0,
                    handle: None,
                };
                out.push(Found { look, leaf });
            };
            let back = [-d[0], -d[1]];
            if two || swing & 1 == 0 {
                one(from, d);
            }
            if two || swing & 1 == 1 {
                one(to, back);
            }
        }
    }
}

/// A leaf from its hinge, and its handle from the leaf's free edge: the same for every width.
fn drawn(look: Look) -> (Part, Option<Part>) {
    let wood = Skin::Finish(look.finish);
    let (wide, tall) = (look.wide as f64 * 0.1, look.tall as f64 * 0.1);
    let (mut own, mut grip) = (Build::default(), Build::default());
    let end = GAP + wide;
    let mut block = |skin, t: [f64; 2], o, z| {
        if skin == wood {
            return own.block(skin, [0.0; 2], [1.0, 0.0], t, o, z);
        }
        let near = t.map(|t| ((t - end) * 1000.0).round() * 0.001);
        grip.block(skin, [0.0; 2], [1.0, 0.0], near, o, z);
    };
    leaf(&mut block, wood, look.style, [GAP, end], [0.0, tall], false, false);
    let mut part = own.parts.remove(0);
    part.solids = vec![Solid {
        centre: [GAP + wide * 0.5, 0.0, tall * 0.5].map(|v| (v * 0.01) as f32),
        half: [(wide * 0.005) as f32, HALF_THICK, (tall * 0.005) as f32],
        turn: 0.0,
        tilt: 0.0,
    }];
    (part, grip.parts.pop())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Opening, Room, Storey, Wall};

    /// 8 m by 8 m, a wall across from the south to the north with these doors in it.
    fn across(doors: &[Opening]) -> Plan {
        let mut p = Plan::default();
        p.walls.push(Wall { a: [0, -400], b: [0, 400], thick: 10, left: 1, right: 2, ..Wall::default() });
        p.rooms.push(Room { at: [200, 0], floor: 3, ceiling: 1, ..Room::default() });
        p.openings.extend(doors.iter().map(|o| Opening { wall: 4, ..*o }));
        p.check().unwrap();
        p
    }

    fn door(at: i32, style: u8, swing: u8) -> Opening {
        Opening { style, at, wide: 90, high: 210, swing: Some(swing), ..Opening::default() }
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 2e-3)
    }

    /// Where a model's box is in the plan, for a leaf open by so much: its middle and its way.
    fn stands(h: &Hung, l: &Leaf, open: f32) -> ([f32; 3], [f32; 3]) {
        let s = h.models[l.model].solids[0];
        let m = l.at(open, s.centre[0]);
        ([m[0], m[1], m[2] + s.centre[2]], s.half)
    }

    #[test]
    fn each_of_the_four_ways_closes_its_frame_and_stands_open_where_it_was_drawn() {
        for swing in 0..4 {
            for style in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] {
                let p = across(&[door(400, style, swing)]);
                let (walls, h) = build_hung(&p, 24);
                let two = single(style).1;
                assert_eq!((h.leaves.len(), h.drawn, numbers(&p)), (1 + usize::from(two), 0, vec![1]), "{style} {swing}");
                // Open: the boxes of the leaves drawn in the walls.
                let whole = build(&p);
                let boxes = |s: &Shape| s.parts.iter().flat_map(|p| p.solids.clone()).collect::<Vec<_>>();
                let (with, without) = (boxes(&whole), boxes(&walls));
                let gone: Vec<Solid> = with.iter().copied().filter(|s| !without.contains(s)).collect();
                assert_eq!((gone.len(), with.len() - without.len()), (h.leaves.len(), h.leaves.len()));
                for l in &h.leaves {
                    let (m, half) = stands(&h, l, 1.0);
                    let was = gone.iter().find(|g| (g.centre[0] - m[0]).hypot(g.centre[1] - m[1]) < 0.005);
                    let was = was.unwrap_or_else(|| panic!("{style} {swing}: {m:?} not in {gone:?}"));
                    assert!((was.half[0] - half[0]).abs() < 1e-3 && (was.turn - l.way(1.0)).sin().abs() < 1e-3);
                    // Closed: along the wall, between the sides of the frame, inside its thickness.
                    for far in [GAP as f32 * 0.01, l.reach] {
                        let q = l.at(0.0, far);
                        assert!(q[0].abs() < 0.05 && (-0.431..=0.431).contains(&q[1]), "{style} {swing}: {q:?}");
                    }
                    // To the west of a wall that goes north with the first two.
                    assert_eq!(l.at(1.0, l.reach)[0] < 0.0, swing & 2 == 0);
                    assert!((l.hinge[2] - 0.005).abs() < 1e-6 && (l.tall - 2.075).abs() < 1e-3);
                }
                // The whole frame is closed: no gap in the middle of two.
                let wide: f32 = h.leaves.iter().map(|l| l.reach - 0.02).sum();
                assert!((wide - 0.86).abs() < 2e-3, "{wide}");
                let free = h.leaves[0].at(0.0, h.leaves[0].reach);
                match two {
                    true => assert!(near(free, h.leaves[1].at(0.0, h.leaves[1].reach))),
                    // At its other end with 1 more.
                    false => assert_eq!(h.leaves[0].hinge[1] > 0.0, swing & 1 == 1),
                }
            }
        }
    }

    #[test]
    fn a_leaf_sweeps_a_quarter_and_never_the_other_side_of_the_wall() {
        for swing in 0..4 {
            let (_, h) = build_hung(&across(&[door(400, 0, swing)]), 24);
            let l = h.leaves[0];
            let side = if swing & 2 == 0 { -1.0 } else { 1.0 };
            for i in 0..=20 {
                let q = l.at(i as f32 / 20.0, l.reach);
                assert!(q[0] * side > 0.04, "{swing}: {q:?}");
            }
        }
    }

    #[test]
    fn what_is_drawn_of_a_leaf_is_what_the_walls_had_of_it() {
        let p = across(&[door(400, 5, 1)]);
        let (walls, h) = build_hung(&p, 24);
        // Square metres, for the seams of the finishes fall elsewhere.
        let area = |s: &[Part]| {
            let of = |p: &Part, f: &[u32; 3]| {
                let [a, b, c] = f.map(|i| p.corners[i as usize].at);
                let (u, v): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k]));
                let n: [f32; 3] = std::array::from_fn(|k| u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]);
                f64::from(n.iter().map(|n| n * n).sum::<f32>().sqrt()) * 0.5
            };
            s.iter().map(|p| p.faces.iter().map(|f| of(p, f)).sum::<f64>()).sum::<f64>()
        };
        let (with, without, leaf) = (area(&build(&p).parts), area(&walls.parts), area(&h.models));
        assert!(leaf > 3.5 && (without + leaf - with).abs() < 0.02, "{with} {without} {leaf}");
        let (low, high) = h.models[h.leaves[0].model].bounds();
        assert!(near(low, [0.02, -0.028, 0.0]) && near(high, [h.leaves[0].reach, 0.028, h.leaves[0].tall]), "{low:?} {high:?}");
        assert!(h.models.iter().all(|m| m.corners.len() < MOST_CORNERS));
        let (grip, far) = h.leaves[0].handle.unwrap();
        assert!(h.models[grip].solids.is_empty() && far == h.leaves[0].reach);
    }

    #[test]
    fn doors_of_one_look_share_a_model_and_all_share_one_handle() {
        let p = across(&[door(100, 0, 0), door(300, 0, 3), door(500, 1, 1), Opening { wide: 120, ..door(700, 0, 2) }]);
        let (_, h) = build_hung(&p, 24);
        assert_eq!((h.leaves.len(), h.models.len()), (4, 4), "three looks and a handle");
        assert!(h.leaves[0].model == h.leaves[1].model && h.leaves[0].handle.unwrap().0 == h.leaves[3].handle.unwrap().0);
        assert!(h.leaves[3].reach > h.leaves[0].reach);
        // A handle's own finish: one model for all of the leaf.
        let steel = across(&[Opening { leaf: Some(STEEL), ..door(400, 0, 0) }]);
        let (_, h) = build_hung(&steel, 24);
        assert_eq!((h.models.len(), h.leaves[0].handle), (1, None));
    }

    #[test]
    fn without_enough_models_the_looks_of_few_doors_stand_open_in_the_walls() {
        let p = across(&[door(100, 1, 0), door(300, 0, 0), door(500, 0, 1), door(700, 2, 0)]);
        let (_, h) = build_hung(&p, 2);
        assert_eq!((h.models.len(), h.drawn), (2, 2));
        assert_eq!(h.leaves.iter().map(|l| l.door).collect::<Vec<_>>(), [2, 3], "the look of two doors first");
        let (walls, none) = build_hung(&p, 1);
        assert_eq!((none.models.len(), none.leaves.len(), none.drawn), (0, 0, 4));
        let whole = build(&p);
        assert!(walls.parts.iter().map(Part::mark).eq(whole.parts.iter().map(Part::mark)), "as before, all of it");
    }

    #[test]
    fn only_a_whole_door_between_two_rooms_has_hinges() {
        let frame = Opening { swing: None, ..door(100, 0, 0) };
        let arch = Opening { kind: Hole::Arch, ..door(300, 0, 0) };
        let mut p = across(&[frame, arch, Opening { shut: true, ..door(600, 0, 0) }]);
        // The way out, in an outer wall, stays as it is.
        p.openings[0].swing = Some(0);
        assert_eq!(numbers(&p), [3]);
        assert!(build_hung(&p, 24).1.leaves[0].starts_shut);
        // Upstairs the numbers go on, from that floor up.
        let up = across(&[door(400, 0, 0)]);
        p.stairs = vec![crate::plan::Stair { at: [-200, 0], turn: 0, flight: crate::plan::Flight::Half, wide: 80, finish: 5, ladder: false }];
        p.above = vec![Storey::from(up)];
        p.check().unwrap();
        assert_eq!(numbers(&p), [3, 5]);
        let (_, h) = build_hung(&p, 24);
        assert!((h.leaves[1].storey, h.leaves[1].model) == (1, h.leaves[0].model) && (h.leaves[1].hinge[2] - 3.055).abs() < 1e-5);
        // Another wall goes through it.
        let mut cut = across(&[door(400, 0, 0)]);
        cut.walls.push(Wall { a: [-400, 0], b: [400, 0], thick: 10, left: 1, right: 2, ..Wall::default() });
        assert!(numbers(&cut).is_empty());
    }

    #[test]
    fn every_ready_made_interior_closes_and_few_models_are_enough() {
        for m in crate::ready::MODELS {
            let p = m.plan(crate::edit::Size::guess_of);
            let doors = numbers(&p);
            let wanted = std::iter::once(&p.openings).chain(p.above.iter().map(|s| &s.openings)).flatten().filter(|o| o.kind == Hole::Door && o.swing.is_some()).count();
            let (walls, h) = build_hung(&p, 24);
            println!("{}: {} doors, {} leaves, {} models, {} parts", m.key, doors.len(), h.leaves.len(), h.models.len(), walls.parts.len());
            assert!(doors.len() == wanted && h.drawn == 0 && h.models.len() <= 8, "{}: {} of {wanted}", m.key, doors.len());
        }
    }
}
