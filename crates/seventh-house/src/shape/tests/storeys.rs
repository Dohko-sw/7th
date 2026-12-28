//! Storeys, the holes between them and stairs.

use super::*;
use crate::plan::{Flight, Light, Stair, Storey};

const FLIGHTS: [Flight; 3] = [Flight::Straight, Flight::Quarter, Flight::Half];

fn stair(flight: Flight, at: [i32; 2], turn: i32) -> Stair {
    Stair { at, turn, flight, wide: 100, finish: 16 }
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
            closed_at(&name, &p.storey(n).unwrap(), f64::from(p.base(n)), &p.wells(1), &s, 250);
        }
    }
}

#[test]
fn one_walks_up_to_the_floor_above_without_a_jolt_nor_a_blow() {
    for (name, p) in all_ways() {
        let s = boxes(&build(&p));
        let way = way_up(&p.stairs[0], p.height + SLAB);
        let mut z = 0.0;
        for leg in way.windows(2) {
            let (d, len) = (rooms::unit(sub(leg[1], leg[0])), far(leg[0], leg[1]));
            for i in 0..=(len / 4.0) as usize {
                let q = along(leg[0], d, i as f64 * 4.0);
                let now = ground(&s, q, z + 0.3);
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
    let mut p = two(stair(Flight::Half, [0, 0], 0));
    p.above[0].stairs = vec![stair(Flight::Straight, [-300, 0], 0)];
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
