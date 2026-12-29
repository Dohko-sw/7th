//! The walls that move as solid faces over the picture, for as long as the picture's own do not follow
//! ([`Scene::follows`](crate::house::scene::Scene::follows)): something grows under the pointer all
//! the same. There is no depth over the picture: those further from the eye are drawn first, and
//! what faces away is left out.

use seventh_house::edit::{Overlay, Tint};
use seventh_house::plan::Wall;
use seventh_house::Plan;

use crate::house::scene::down_in;

type P = [f64; 3];

/// Of a wall that is down, in centimetres.
const FOOT: f64 = 14.0;
/// The nearest, if there are more.
const MOST: usize = 60;
/// Light from above and from one side.
const TOP: f32 = 1.0;
const SIDES: (f32, f32) = (0.72, 0.92);

struct Face {
    points: [P; 4],
    strong: f32,
    /// How far its wall and it are.
    far: (f64, f64),
}

/// The walls of a draft that are not as in the plan, `base` over its floor; `eye` in the plan's
/// centimetres.
pub(super) fn moving(plan: &Plan, down: &[bool], draft: &Plan, base: f64, eye: P, o: &mut Overlay) {
    let low = down_in(&plan.walls, down, &draft.walls);
    let mut all: Vec<Face> = Vec::new();
    for (i, w) in draft.walls.iter().enumerate() {
        if !same(plan, draft, w, i) {
            let high = if low.get(i) == Some(&true) { FOOT } else { f64::from(draft.height) };
            wall(draft, i, [base, base + high], eye, &mut all);
        }
    }
    all.sort_by(|a, b| b.far.0.total_cmp(&a.far.0).then(b.far.1.total_cmp(&a.far.1)));
    let skip = all.len().saturating_sub(MOST);
    for f in all.into_iter().skip(skip) {
        o.fill(f.points, Tint::Hover, f.strong);
    }
}

/// The plan has this wall too, with the same openings.
fn same(plan: &Plan, draft: &Plan, w: &Wall, i: usize) -> bool {
    let holes = |p: &Plan, i: usize| -> Vec<_> { p.openings.iter().filter(|o| o.wall == i).map(|o| (o.at, o.wide, o.sill, o.high)).collect() };
    let was = plan.walls.iter().position(|v| (v.a, v.b, v.thick) == (w.a, w.b, w.thick));
    was.is_some_and(|k| holes(plan, k) == holes(draft, i))
}

fn wall(plan: &Plan, i: usize, [low, high]: [f64; 2], eye: P, all: &mut Vec<Face>) {
    let w = &plan.walls[i];
    let len = f64::from(w.length());
    if len < 1.0 {
        return;
    }
    let d = [0, 1].map(|k| f64::from(w.b[k] - w.a[k]) / len);
    let half = f64::from(w.thick) * 0.5;
    let at = |t: f64, o: f64, z: f64| [f64::from(w.a[0]) + d[0] * t - d[1] * o, f64::from(w.a[1]) + d[1] * t + d[0] * o, z];
    let apart = |p: P| (0..3).map(|k| (p[k] - eye[k]).powi(2)).sum::<f64>();
    let far = apart(at(len * 0.5, 0.0, (low + high) * 0.5));
    let mut face = |points: [P; 4], out: P, strong: f32| {
        let middle: P = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() * 0.25);
        if (0..3).map(|k| (eye[k] - middle[k]) * out[k]).sum::<f64>() > 0.0 {
            all.push(Face { points, strong, far: (far, apart(middle)) });
        }
    };
    // What is left of it between the openings: from, to, low, high.
    let mut holes: Vec<[f64; 4]> = plan.openings.iter().filter(|o| o.wall == i).map(|o| {
        let [at, wide, sill, tall] = [o.at, o.wide, o.sill, o.high].map(f64::from);
        [(at - wide * 0.5).max(0.0), (at + wide * 0.5).min(len), (low + sill).min(high), (low + sill + tall).min(high)]
    }).collect();
    holes.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut pieces = Vec::new();
    let mut from = 0.0;
    for [a, b, sill, top] in holes {
        pieces.extend([[from, a, low, high], [a, b, low, sill], [a, b, top, high]]);
        from = b;
    }
    pieces.push([from, len, low, high]);
    for [a, b, z, top] in pieces.into_iter().filter(|p| p[1] - p[0] > 0.5 && p[3] - p[2] > 0.5) {
        for side in [half, -half] {
            let out = [-d[1] * side, d[0] * side, 0.0];
            // One of the two sides of a corner is always darker than the other.
            let strong = SIDES.0 + (SIDES.1 - SIDES.0) * (out[0] / half * 0.8 + out[1] / half * 0.6).abs() as f32;
            face([at(a, side, z), at(b, side, z), at(b, side, top), at(a, side, top)], out, strong);
        }
    }
    for (t, way) in [(0.0, -1.0), (len, 1.0)] {
        face([at(t, -half, low), at(t, half, low), at(t, half, high), at(t, -half, high)], [d[0] * way, d[1] * way, 0.0], SIDES.0);
    }
    face([at(0.0, -half, high), at(len, -half, high), at(len, half, high), at(0.0, half, high)], [0.0, 0.0, 1.0], TOP);
}

#[cfg(test)]
mod tests {
    use super::*;
    use seventh_house::plan::{Hole, Opening};

    fn faces(draft: &Plan, down: &[bool], eye: P) -> Overlay {
        let mut o = Overlay::default();
        moving(&Plan::default(), down, draft, 0.0, eye, &mut o);
        o
    }

    #[test]
    fn only_what_moves_is_drawn_from_far_to_near_and_what_faces_away_is_not() {
        let eye = [0.0, -2_000.0, 1_500.0];
        assert!(faces(&Plan::default(), &[], eye).fills.is_empty());
        let mut d = Plan::default();
        // The north wall goes 1 m further, and the two that meet it follow.
        (d.walls[2].a[1], d.walls[2].b[1], d.walls[1].b[1], d.walls[3].a[1]) = (500, 500, 500, 500);
        let o = faces(&d, &[], eye);
        // The south side and the top of the one, and of each other one side, one end and the top.
        assert_eq!(o.fills.len(), 2 + 3 + 3);
        let from = |f: &seventh_house::edit::Fill| {
            let eye = seventh_house::talk::VOID;
            let m = f.points.iter().fold([0.0; 3], |m: [f32; 3], p| std::array::from_fn(|k| m[k] + (p[k] - eye[k]) * 25.0));
            (m[1] + 2_000.0).hypot(m[2] - 1_500.0).hypot(m[0])
        };
        assert!(from(&o.fills[0]) > from(&o.fills[7]));
        assert!(o.fills.iter().all(|f| f.strong > 0.5 && f.strong <= 1.0));
        // Down, only its foot is there.
        let high = |o: &Overlay| o.fills.iter().flat_map(|f| &f.points).fold(f32::MIN, |h, p| h.max(p[2])) - seventh_house::talk::VOID[2];
        assert!((high(&o) - 2.8).abs() < 0.001);
        assert!((high(&faces(&d, &[false, true, true, true], eye)) - 0.14).abs() < 0.001);
    }

    #[test]
    fn an_opening_that_slides_leaves_a_hole_in_its_wall() {
        let mut d = Plan::default();
        d.openings[0] = Opening { wall: 0, kind: Hole::Window, style: 0, at: 300, wide: 100, sill: 90, high: 100, ..Opening::default() };
        let o = faces(&d, &[], [0.0, -2_000.0, 100.0]);
        // Left, under, over and right of it; the eye is under the top, and in front of neither end.
        assert_eq!(o.fills.len(), 4);
        let hole = |p: &[f32; 3]| (p[0] - seventh_house::talk::VOID[0] + 1.0).abs() < 0.4 && (p[2] - 301.4).abs() < 0.4;
        assert!(o.fills.iter().flat_map(|f| &f.points).all(|p| !hole(p)));
    }
}
