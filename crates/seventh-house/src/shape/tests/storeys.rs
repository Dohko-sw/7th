//! Storeys, the holes between them and stairs.

use super::*;
use crate::plan::{Flight, Light, Stair, Storey};

const FLIGHTS: [Flight; 3] = [Flight::Straight, Flight::Quarter, Flight::Half];

fn stair(flight: Flight, at: [i32; 2], turn: i32) -> Stair {
    Stair { at, turn, flight, wide: 100, finish: 16, ladder: false }
}

/// The first square with another one over it.
fn two(s: Stair) -> Plan {
    let mut p = Plan { stairs: vec![s], ..Plan::default() };
    let mut above = Plan { height: 250, openings: vec![hole(1, Hole::Window, 1, 200, 100, 90, 120)], ..Plan::default() };
    above.rooms[0].floor = 25;
    above.lights = vec![Light { at: [0, 0, 220], colour: [255; 3], power: 40, reach: 600 }];
    p.above = vec![Storey::from(above)];
    p.check().unwrap();
    p
}

fn holes(p: &Plan, n: usize) -> Vec<wells::Well> {
    let voids = p.storey(n).unwrap().voids;
    p.wells(n).into_iter().map(|w| w.to_vec()).chain(voids.iter().flat_map(Hollow::pieces)).collect()
}

fn all_ways() -> Vec<(String, Plan)> {
    FLIGHTS.into_iter().flat_map(|f| [0, 90, 180, 37].map(|turn| (format!("{f:?} at {turn}"), two(stair(f, [40, -20], turn))))).collect()
}

/// From the first step to the floor above, in the stairs' own rectangle.
fn way_up(s: &Stair, rise: i32) -> Vec<P2> {
    let [w, l] = s.size(rise).map(f64::from);
    let n = Stair::steps(rise);
    let (first, second) = (f64::from((n - n / 2) * 26), f64::from(n / 2 * 26));
    let half = f64::from(s.wide) * 0.5;
    let own = match s.flight {
        _ if s.ladder => vec![[w * 0.5, -40.0], [w * 0.5, l + 40.0]],
        Flight::Straight => vec![[half, -40.0], [half, l + 40.0]],
        Flight::Quarter => vec![[second + half, -40.0], [second + half, first + half], [-40.0, first + half]],
        Flight::Half => vec![[w - half, -40.0], [w - half, first + half], [half, first + half], [half, -40.0]],
    };
    let c = s.corners(rise);
    let x = rooms::unit(sub(c[1], c[0]));
    own.into_iter().map(|p| along(along(c[0], x, p[0]), left(x), p[1])).collect()
}

/// The highest thing under a height, metres.
fn ground(s: &[Solid], p: P2, from: f64) -> f64 {
    let mut z = from;
    while !s.iter().any(|b| inside(b, [p[0] as f32 * 0.01, p[1] as f32 * 0.01, z as f32])) {
        z -= 0.005;
        assert!(z > -0.5, "nothing to stand on at {p:?}");
    }
    z
}

fn boxes(s: &Shape) -> Vec<Solid> {
    s.parts.iter().flat_map(|p| p.solids.clone()).collect()
}

#[test]
fn both_storeys_are_closed_and_stairs_show_their_front_from_everywhere() {
    for (name, p) in all_ways() {
        let s = build(&p);
        sound(&name, &s);
        for n in 0..2 {
            closed_at(&name, &p.storey(n).unwrap(), f64::from(p.base(n)), &holes(&p, 1), &s, 250);
        }
    }
}

#[test]
fn one_walks_up_to_the_floor_above_without_a_jolt_nor_a_blow() {
    for (name, p) in all_ways() {
        walks_up(&name, &p, &boxes(&build(&p)));
    }
}

fn walks_up(name: &str, p: &Plan, s: &[Solid]) {
    let way = way_up(&p.stairs[0], p.height + SLAB);
    let mut z = 0.0;
    for leg in way.windows(2) {
        let (d, len) = (rooms::unit(sub(leg[1], leg[0])), far(leg[0], leg[1]));
        for i in 0..=(len / 4.0) as usize {
            // Not on the line between two boxes.
            let q = along(leg[0], d, i as f64 * 4.0 + 0.37);
            let now = ground(s, q, z + 0.3);
            assert!((now - z).abs() < 0.06, "{name}: from {z} to {now} at {q:?}");
            z = now;
            for up in [0.25, 0.9, 1.4, 1.85] {
                let head = [q[0] as f32 * 0.01, q[1] as f32 * 0.01, (z + up) as f32];
                assert!(!s.iter().any(|b| inside(b, head)), "{name}: something {up} over {q:?}, {z}");
            }
        }
    }
    assert!((z - f64::from(p.base(1)) * 0.01).abs() < 0.02, "{name}: {z}");
}

fn ladder(at: [i32; 2], turn: i32) -> Stair {
    Stair { wide: 80, ladder: true, ..stair(Flight::Straight, at, turn) }
}

/// Nothing stops a body that is taken up a ladder but the ladder, and the invisible bar at its top.
fn climbs(name: &str, p: &Plan, s: &[Solid]) {
    for c in crate::ladder::climbs(p) {
        for i in 0..=150 {
            let q = c.feet(f64::from(i) / 150.0);
            for up in [5.0, 60.0, 120.0, 180.0] {
                let at = [q[0], q[1], q[2] + up].map(|v| (v * 0.01) as f32);
                // The bar at the top is the one thing in the way: nothing holds the body there.
                let hit: Vec<&Solid> = s.iter().filter(|b| inside(b, at)).collect();
                assert!(hit.iter().all(|b| b.half[2] < 0.06 || (b.half[1] - 0.015).abs() < 0.02), "{name}: {at:?} in {hit:?}");
            }
        }
        for at in [c.way[0], c.way[3]] {
            let z = if at == c.way[0] { 0.3 } else { f64::from(c.high) * 0.01 + 0.3 };
            let low = ground(s, at, z);
            assert!((z - 0.3 - low).abs() < 0.02, "{name}: one stands on nothing at {at:?}");
        }
    }
}

#[test]
fn a_ladder_is_whole_and_nobody_falls_where_one_steps_off_it() {
    for turn in [0, 90, 180, 37] {
        let (name, p) = (format!("ladder at {turn}"), two(ladder([40, -20], turn)));
        let s = build(&p);
        sound(&name, &s);
        for n in 0..2 {
            closed_at(&name, &p.storey(n).unwrap(), f64::from(p.base(n)), &holes(&p, 1), &s, 250);
        }
        climbs(&name, &p, &boxes(&s));
        assert_eq!(falls(&p, &s), Vec::<P2>::new(), "{name}");
        // One does not go through it.
        let c = crate::ladder::climbs(&p)[0];
        let (a, b) = (c.way[0], crate::ladder::at(&p.stairs[0], [0.0, 60.0]));
        let through = (0..100).map(|i| along(a, sub(b, a), f64::from(i) * 0.01)).any(|q| boxes(&s).iter().any(|k| inside(k, [q[0] as f32 * 0.01, q[1] as f32 * 0.01, 1.0])));
        assert!(through, "{name}");
    }
}

/// Of plans made by one action: whole, closed, one gets up, and falls nowhere but down the stairs.
#[test]
fn a_mezzanine_made_at_once_is_whole_and_nobody_falls_from_it() {
    use crate::page::Do;
    let turned: Vec<[i32; 2]> = [[0, 0], [700, 0], [700, 600], [0, 600]].map(|q: [i32; 2]| {
        let (s, c) = 30f64.to_radians().sin_cos();
        let [x, y] = q.map(f64::from);
        [(x * c - y * s).round() as i32, (x * s + y * c).round() as i32]
    }).to_vec();
    let of = |c: &[[i32; 2]], entry| {
        let walls = (0..c.len()).map(|i| crate::plan::Wall { a: c[i], b: c[(i + 1) % c.len()], ..Plan::default().walls[0] }).collect();
        let middle = [(c[0][0] + c[2][0]) / 2, (c[0][1] + c[2][1]) / 2];
        let room = crate::plan::Room { at: middle, ..Plan::default().rooms[0].clone() };
        Plan { walls, openings: Vec::new(), lights: Vec::new(), rooms: vec![room], entry, ..Plan::default() }
    };
    let plans = [
        ("the first", Plan::default()),
        ("small", of(&[[0, 0], [300, 0], [300, 320], [0, 320]], [60, 60])),
        ("an L", of(&[[0, 0], [900, 0], [900, 400], [400, 400], [400, 800], [0, 800]], [800, 100])),
        ("turned", of(&turned, [20, 130])),
        ("long", of(&[[0, 0], [1_200, 0], [1_200, 400], [0, 400]], [60, 60])),
    ];
    let mut made = 0;
    for (name, plan) in plans {
        for (ladder, mezzanine) in [(false, true), (true, true), (false, false), (true, false)] {
            let mut e = crate::edit::Editor::new(plan.clone());
            e.command(Do::Up { ladder, mezzanine });
            let p = e.plan();
            if p.above.is_empty() {
                continue;
            }
            made += 1;
            let (name, s) = (format!("{name}, ladder {ladder}, mezzanine {mezzanine}"), build(p));
            sound(&name, &s);
            for n in 0..2 {
                closed_at(&name, &p.storey(n).unwrap(), f64::from(p.base(n)), &holes(p, 1), &s, 250);
            }
            if ladder {
                climbs(&name, p, &boxes(&s));
                assert_eq!(falls(p, &s), Vec::<P2>::new(), "{name}");
                continue;
            }
            walks_up(&name, p, &boxes(&s));
            let (w, l) = (p.wells(1)[0], stairs::Laid::of(&p.stairs[0], p.height));
            let (side, on) = l.arrival;
            let way = rooms::unit(sub(w[(side + 1) % 4], w[side]));
            for q in falls(p, &s) {
                let r = sub(q, w[side]);
                let (t, o) = (r[0] * way[0] + r[1] * way[1], rooms::cross(way, r));
                assert!((on[0] - 14.0..=on[1] + 14.0).contains(&t) && (-1.0..=50.0).contains(&o), "{name}: one falls at {q:?}, {:?}", p.stairs);
            }
        }
    }
    assert!(made >= 18, "{made}");
}

#[test]
fn a_rail_keeps_one_from_falling_but_not_from_arriving() {
    for (name, p) in all_ways() {
        let s = boxes(&build(&p));
        let (w, floor) = (p.wells(1)[0], p.base(1) as f32 * 0.01);
        let arrival = *way_up(&p.stairs[0], p.height + SLAB).last().unwrap();
        let mut open = 0;
        for i in 0..4 {
            let (a, b) = (w[i], w[(i + 1) % 4]);
            let (d, len) = (rooms::unit(sub(b, a)), far(a, b));
            for t in (0..(len / 5.0) as usize).map(|t| t as f64 * 5.0 + 2.5) {
                let q = along(a, d, t);
                let held = s.iter().any(|b| inside(b, [q[0] as f32 * 0.01, q[1] as f32 * 0.01, floor + 0.5]));
                // The arrival is 40 cm out of the middle of what is open.
                let here = far(q, arrival) < 40.0f64.hypot(46.0);
                assert!(!(here && held), "{name}: a rail where one arrives, {q:?}");
                assert!(here || held || far(q, arrival) < 40.0f64.hypot(56.0), "{name}: one falls at {q:?}");
                open += usize::from(!held);
            }
        }
        assert!((18..=22).contains(&open), "{name}: {open}");
    }
}

#[test]
fn stairs_along_a_wall_have_no_rail_there() {
    // Against the east wall, whose side is at 392.5.
    let p = two(stair(Flight::Straight, [342, 0], 0));
    let s = build(&p);
    sound("by the wall", &s);
    let rails = boxes(&s).iter().filter(|b| (b.half[1] - 0.03).abs() < 1e-4).map(|b| b.centre[0]).collect::<Vec<_>>();
    assert!(!rails.is_empty() && rails.iter().all(|x| *x < 3.6), "{rails:?}");
}

#[test]
fn the_hole_goes_through_the_floor_and_the_ceiling_under_it() {
    for (name, p) in all_ways() {
        let s = build(&Plan { stairs: p.stairs.clone(), ..p.clone() });
        let [x, y] = p.stairs[0].at.map(|v| f64::from(v) * 0.01);
        // From a storey's middle height, straight up and down over the middle of the stairs.
        let all = faces(&s);
        let up = look(&all, [x + 0.013, y + 0.007, 2.9], [0.0, 0.0, 1.0]).unwrap();
        assert!((up.0 + 2.9 - f64::from(p.base(1) + 250) * 0.01).abs() < 0.02, "{name}: {up:?}");
        let down = look(&all, [x + 0.013, y + 0.007, 3.5], [0.0, 0.0, -1.0]).unwrap();
        assert!(down.0 > 0.7, "{name}: {down:?}");
        assert!(ground(&boxes(&s), [x * 100.0 + 1.3, y * 100.0 + 0.7], 3.5) < 2.7, "{name}");
    }
}

#[test]
fn stairs_to_nowhere_leave_the_ceiling_whole() {
    for f in FLIGHTS {
        let p = Plan { stairs: vec![stair(f, [0, 0], 0)], ..Plan::default() };
        let s = build(&p);
        sound("to nowhere", &s);
        assert!((look(&faces(&s), [0.013, 0.007, 2.7], [0.0, 0.0, 1.0]).unwrap().0 - 0.1).abs() < 0.01);
    }
}

#[test]
fn from_a_storey_those_under_it_are_grey_and_those_over_it_are_not_there() {
    views_of(stair(Flight::Half, [0, 0], 0), stair(Flight::Straight, [-300, 0], 0));
}

#[test]
fn the_views_from_a_storey_are_the_same_with_ladders() {
    views_of(ladder([0, 0], 0), ladder([-300, 0], 90));
}

fn views_of(first: Stair, second: Stair) {
    let mut p = two(first);
    p.above[0].stairs = vec![second];
    p.above.push(p.above[0].clone());
    p.above[1].stairs.clear();
    p.check().unwrap();
    let marks = |s: &Shape| s.parts.iter().map(|p| (p.skin, p.mark())).collect::<Vec<_>>();
    let whole = boxes(&build_on(&p, None, &[], true));
    let mut black = None;
    for on in 0..3 {
        for down in [vec![], vec![true, false, false, true]] {
            let s = build_on(&p, Some(on), &down, true);
            sound("a view", &s);
            assert_eq!(s.parts.len(), s.storeys.len());
            assert!(s.parts.len() <= 24, "{}", s.parts.len());
            assert_eq!(boxes(&s), whole, "one bumps into the same everywhere");
            for (part, storey) in s.parts.iter().zip(&s.storeys) {
                let (low, high) = part.bounds();
                match part.skin {
                    Skin::Black => assert_eq!(*storey, 0),
                    Skin::Grey(_) => {
                        assert!(*storey == 0 && on > 0 && high[2] <= p.base(on) as f32 * 0.01 + 1.2, "{high:?}");
                    }
                    _ => assert!(*storey == on && low[2] >= p.base(on) as f32 * 0.01 - 0.26, "{low:?}"),
                }
                assert!(part.solids.is_empty() || part.skin == Skin::Black);
            }
            let dark: Vec<_> = marks(&s).into_iter().filter(|m| m.0 == Skin::Black).collect();
            assert_eq!(*black.get_or_insert(dark.clone()), dark, "what one bumps into stays the same models");
        }
    }
    // Only the walls of the storey one is on go down.
    let grey = |down: &[bool]| marks(&build_on(&p, Some(1), down, true)).into_iter().filter(|m| matches!(m.0, Skin::Grey(_))).collect::<Vec<_>>();
    assert_eq!(grey(&[]), grey(&[true; 4]));
}

#[test]
fn from_above_each_storey_shows_only_fronts() {
    for (name, p) in all_ways() {
        for on in 0..2 {
            for down in views(&p.storey(on).unwrap()) {
                let all = faces(&build_on(&p, Some(on), &down, true));
                let mut d = Dice(0xBEEF);
                let wrong = (0..500).filter(|_| {
                    let from = [d.within(-15.0, 15.0), d.within(-15.0, 15.0), d.within(12.0, 22.0)];
                    let to = [d.within(-4.0, 4.0), d.within(-4.0, 4.0), 0.0];
                    !look(&all, from, less(to, from)).is_some_and(|s| s.1)
                }).count();
                assert!(wrong <= 3, "{name} on {on}, {down:?}: {wrong}");
            }
        }
    }
}

#[test]
fn four_full_storeys_fit() {
    let mut p = full();
    let quarter = |p: &mut Plan| {
        p.walls.truncate(MOST_WALLS / 4);
        p.openings.truncate(MOST_OPENINGS / 4);
        p.openings.retain(|o| o.wall < MOST_WALLS / 4);
        p.stairs = vec![stair(Flight::Half, [-1_400, -1_400], 0), stair(Flight::Quarter, [-600, -900], 45)];
    };
    quarter(&mut p);
    let one = p.clone();
    for _ in 0..3 {
        p.above.push(Storey::from(one.clone()));
    }
    p.check().unwrap();
    for s in [build(&p), build_on(&p, Some(3), &[], true)] {
        sound("four storeys", &s);
        assert!(s.parts.len() <= 64, "{}", s.parts.len());
    }
}

fn cut(points: &[[i32; 2]], round: i32, up: i32) -> Hollow {
    let mut h = Hollow { points: points.to_vec(), up, finish: Some(40), ..Hollow::default() };
    h.set_round(None, round);
    h.check().unwrap();
    h
}

/// The upper floor with a hole: in the open, along two walls, slanted, one that goes in, round.
fn mezzanines() -> Vec<(&'static str, Plan)> {
    let l = [[-392, -392], [392, -392], [392, -100], [0, -100], [0, 100], [-392, 100]];
    let all: [(&str, &[[i32; 2]], i32); 5] = [
        ("in the open", &[[50, -300], [300, -300], [300, -50], [50, -50]], 0),
        ("along the walls", &[[-392, -392], [392, -392], [392, -50], [-392, -50]], 0),
        ("slanted", &[[-392, -392], [300, -392], [-50, -20], [-392, 60]], 0),
        ("around a corner", &l, 0),
        ("around a round corner", &l, 120),
    ];
    all.map(|(name, points, round)| {
        let mut p = two(stair(Flight::Straight, [-342, 240], 90));
        p.stairs[0].at = [-180, 330];
        p.above[0].voids = vec![cut(points, round, 0)];
        p.check().unwrap();
        (name, p)
    }).into()
}

#[test]
fn a_mezzanine_is_closed_and_one_falls_from_it_only_over_its_rail() {
    for (name, p) in mezzanines() {
        let s = build(&p);
        sound(name, &s);
        for n in 0..2 {
            closed_at(name, &p.storey(n).unwrap(), f64::from(p.base(n)), &holes(&p, 1), &s, 250);
        }
        let (all, void) = (boxes(&s), &p.above[0].voids[0]);
        let (ring, floor) = (void.outline(), p.base(1) as f32 * 0.01);
        // Nothing holds one in the hole, and something does a little out of it.
        let c = void.inside();
        assert!(ground(&all, c, 3.5) < 0.05, "{name}: {}", ground(&all, c, 3.5));
        let mut railed = 0;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let (d, len) = (rooms::unit(sub(b, a)), far(a, b));
            for t in (0..=(len / 5.0) as usize).map(|t| (t as f64 * 5.0).min(len - 0.5)) {
                let edge = along(a, d, t);
                // By a rail, or by a wall with no place to stand before it.
                let held = [0.0, 3.0, 9.0, 15.0, 21.0].map(|o| along(edge, [d[1], -d[0]], o)).iter().any(|q| all.iter().any(|b| inside(b, [q[0] as f32 * 0.01, q[1] as f32 * 0.01, floor + 0.5])));
                // Nobody goes between two rails where they meet.
                assert!(held || t < 5.0 || t > len - 5.0, "{name}: one falls at {edge:?}");
                railed += 1;
                let far_out = along(edge, [d[1], -d[0]], 30.0);
                // Not under another side's rail.
                let off = |j: usize| {
                    let (a, b) = (ring[j], ring[(j + 1) % ring.len()]);
                    let (d, r) = (rooms::unit(sub(b, a)), sub(far_out, a));
                    far(far_out, along(a, d, (r[0] * d[0] + r[1] * d[1]).clamp(0.0, far(a, b))))
                };
                let away = (0..ring.len()).all(|j| off(j) > 8.0);
                if away && rooms::of(&p.storey(1).unwrap()).find(far_out).is_some() && !hollow_holds(&ring, far_out) && far_out.iter().all(|v| v.abs() < 390.0) {
                    let z = ground(&all, far_out, 3.4);
                    assert!((z - f64::from(floor)).abs() < 0.02, "{name}: no floor at {far_out:?}, {z}");
                }
            }
        }
        assert!(railed > 100);
        // Along a wall there is none.
        let rails = all.iter().filter(|b| (b.half[1] - 0.03).abs() < 1e-4 && b.centre[2] > floor);
        assert!(rails.clone().count() > 0 && rails.clone().all(|b| b.centre[0].abs() < 3.93 && b.centre[1].abs() < 3.93), "{name}");
    }
}

fn hollow_holds(ring: &[P2], q: P2) -> bool {
    crate::hollow::holds(ring, q)
}

#[test]
fn a_ceiling_goes_up_and_comes_down_without_a_gap() {
    let l = [[-300, -300], [200, -300], [200, 0], [0, 0], [0, 250], [-300, 250]];
    for (name, up, round) in [("up", 100, 0), ("up and round", 60, 90), ("down", -40, 0), ("down and round", -60, 200), ("another finish", 0, 30)] {
        let p = Plan { ceilings: vec![cut(&l, round, up), cut(&[[250, 100], [390, 100], [390, 390], [250, 390]], 1_500, up)], ..Plan::default() };
        p.check().unwrap();
        for under in [false, true] {
            let s = if under { build_under(&p, 0, &[]) } else { build(&p) };
            sound(name, &s);
            // From under all of it: in what comes down one would see its backs.
            let low = Plan { height: p.height + up.min(0) - 5, ..p.clone() };
            closed_at(name, &low, 0.0, &[], &s, 400);
            for h in &p.ceilings {
                let q = h.inside();
                let seen = look(&faces(&s), up_from(q, 1.5), [0.0, 0.0, 1.0]).unwrap();
                assert!((seen.0 + 1.5 - f64::from(p.height + up) * 0.01).abs() < 0.01 && seen.1, "{name}: {seen:?}");
            }
        }
        // The black roof is over it, whatever light there is outside.
        let roof = build(&p).parts.iter().filter(|p| p.skin == Skin::Black).flat_map(|p| p.corners.clone()).filter(|c| c.at[0].abs() < 4.7 && c.at[2] > 1.0).map(|c| c.at[2]).fold(f32::MAX, f32::min);
        assert!(roof > (p.height + up.max(0)) as f32 * 0.01 + 0.05, "{name}: {roof}");
    }
}

fn up_from(q: P2, z: f64) -> P3 {
    [q[0] * 0.01, q[1] * 0.01, z]
}

#[test]
fn what_is_cut_where_it_cannot_be_is_refused() {
    let square = |up| cut(&[[-100, -100], [100, -100], [100, 100], [-100, 100]], 0, up);
    let mut p = Plan { voids: vec![square(0)], ..Plan::default() };
    assert!(p.check().is_err(), "there is nothing under the ground floor");
    (p.voids, p.ceilings) = (Vec::new(), vec![square(200)]);
    p.check().unwrap();
    assert_eq!((p.top(), p.ceiling_at([0.0, 0.0]), p.ceiling_at([150.0, 0.0])), (480, 480, 280));
    p.ceilings[0].up = -100;
    assert!(p.check().is_err(), "too low to stand under");
    let mut p = two(stair(Flight::Straight, [-300, 0], 0));
    p.ceilings = vec![square(60)];
    assert!(p.check().is_err(), "there is a floor over it");
    p.ceilings[0].up = 20;
    p.above[0].ceilings = vec![square(150)];
    p.check().unwrap();
    assert_eq!(Plan::read(&p.write()), Ok(p.clone()));
    p.above[0].ceilings = vec![square(1); crate::plan::MOST_HOLLOWS];
    assert!(p.check().is_err());
}

/// Where someone 24 cm wide gets to on the floor above, from where they step off the stairs, 6 cm
/// at a time: the places with no floor they come to.
fn falls(p: &Plan, s: &Shape) -> Vec<P2> {
    let floor = p.base(1) as f32 * 0.01;
    let all: Vec<Solid> = boxes(s).into_iter().filter(|b| b.centre[2] + b.half[2] > floor - 0.3 && b.centre[2] - b.half[2] < floor + 1.2).collect();
    let at = |q: P2, z: f32| all.iter().any(|b| inside(b, [q[0] as f32 * 0.01, q[1] as f32 * 0.01, z]));
    // Not on the line between two boxes.
    let start = way_up(&p.stairs[0], p.height + SLAB).last().unwrap().map(|v| v + 0.013);
    let place = |c: [i32; 2]| [start[0] + f64::from(c[0]) * 6.0, start[1] + f64::from(c[1]) * 6.0];
    let (mut seen, mut next, mut out) = (std::collections::HashSet::from([[0, 0]]), vec![[0, 0]], Vec::new());
    while let Some(c) = next.pop() {
        let q = place(c);
        let around = (0..8).map(|i| f64::from(i) * std::f64::consts::FRAC_PI_4).map(|a| [q[0] + a.cos() * 12.0, q[1] + a.sin() * 12.0]);
        if around.chain([q]).any(|q| at(q, floor + 0.55)) {
            continue;
        }
        if !at(q, floor - 0.03) {
            out.push(q);
            continue;
        }
        for by in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            let c = [c[0] + by[0], c[1] + by[1]];
            if seen.insert(c) {
                next.push(c);
            }
        }
    }
    assert!(seen.len() > 60, "{}", seen.len());
    out
}

/// The level rails one goes through on the floor above, from a point to another.
fn rails_between(p: &Plan, s: &Shape, a: P2, b: P2) -> usize {
    let floor = p.base(1) as f32 * 0.01;
    let rails: Vec<Solid> = boxes(s).into_iter().filter(|b| (b.half[1] - 0.03).abs() < 1e-4 && b.tilt == 0.0 && (b.centre[2] - floor - 0.5).abs() < 0.01).collect();
    let n = (far(a, b) * 2.0) as usize;
    let on = |i: usize| {
        let q = along(a, rooms::unit(sub(b, a)), i as f64 * 0.5);
        rails.iter().position(|r| inside(r, [q[0] as f32 * 0.01, q[1] as f32 * 0.01, floor + 0.5]))
    };
    let mut all: Vec<usize> = (0..=n).filter_map(on).collect();
    all.dedup();
    all.len()
}

#[test]
fn a_mezzanine_beside_straight_stairs_has_one_rail_with_them_and_nobody_falls() {
    one_rail(Flight::Straight);
}

#[test]
fn a_mezzanine_beside_a_quarter_has_one_rail_with_it_and_nobody_falls() {
    one_rail(Flight::Quarter);
}

#[test]
fn a_mezzanine_beside_a_half_has_one_rail_with_it_and_nobody_falls() {
    one_rail(Flight::Half);
}

fn one_rail(f: Flight) {
    for turn in [0, 270] {
        for (gap, rails) in [(-60, 0), (-30, 0), (-5, 1), (0, 1), (3, 1), (8, 1), (15, 1), (30, 1), (48, 1), (80, 2)] {
            for (from, to) in [(-40.0, 80.0), (30.0, 120.0), (60.0, 170.0)] {
                let mut p = two(stair(f, [0, 0], turn));
                let w = p.wells(1)[0];
                // The first long side whose top is not where one comes out.
                let comes = stairs::Laid::of(&p.stairs[0], p.height).arrival.0;
                let i = if comes == 1 { 3 } else { 1 };
                let (d, out) = (rooms::unit(sub(w[(i + 1) % 4], w[i])), rooms::unit(sub(w[i], w[(i + 3) % 4])));
                let q = |t: f64, o: f64| along(along(w[i], d, t), out, o).map(|v| v.round() as i32);
                let gap = f64::from(gap);
                p.above[0].voids = vec![cut(&[q(from, gap), q(from, gap + 110.0), q(to, gap + 110.0), q(to, gap)], 0, 0)];
                let name = format!("{f:?} at {turn}, {gap} from {from} to {to}");
                p.check().unwrap();
                let s = build(&p);
                sound(&name, &s);
                let middle = along(w[i], d, (from.max(0.0) + to) * 0.5);
                let line = [along(middle, out, -20.0), along(middle, out, gap.max(0.0) + 20.0)];
                assert_eq!(rails_between(&p, &s, line[0], line[1]), rails, "{name}");
                // Only back down the stairs, which start level with the floor.
                let l = stairs::Laid::of(&p.stairs[0], p.height);
                let (side, on) = l.arrival;
                let way = rooms::unit(sub(w[(side + 1) % 4], w[side]));
                for q in falls(&p, &s) {
                    let r = sub(q, w[side]);
                    let (t, o) = (r[0] * way[0] + r[1] * way[1], rooms::cross(way, r));
                    assert!((on[0] - 14.0..=on[1] + 14.0).contains(&t) && (-1.0..=50.0).contains(&o), "{name}: one falls at {q:?}");
                }
            }
        }
    }
}

#[test]
fn a_rail_beside_stairs_is_made_as_theirs() {
    let mut p = two(stair(Flight::Straight, [0, 0], 0));
    let [w0, w1, ..] = p.wells(1)[0].map(|q| q.map(|v| v as i32));
    let mut h = cut(&[[w1[0], w0[1] + 50], [w1[0] + 150, w0[1] + 50], [w1[0] + 150, w0[1] + 200], [w1[0], w0[1] + 200]], 0, 0);
    h.finish = None;
    assert_eq!(h.rail(&p.coming(1)), Some(16));
    h.points.iter_mut().for_each(|q| q[0] += 100);
    assert_eq!(h.rail(&p.coming(1)), None);
    h.finish = Some(3);
    p.above[0].voids = vec![h.clone()];
    assert_eq!(h.rail(&p.coming(1)), Some(3));
}
