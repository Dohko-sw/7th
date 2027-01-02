use super::*;
use crate::act::{all_used, spots, ARMCHAIR, SOFA_LEFT, SOFA_RIGHT};
use crate::plan::Item;

type Box3 = [[f32; 3]; 2];

/// Where a line first comes into one of the boxes.
fn hit(boxes: &[Box3], l: Line) -> Option<[f32; 3]> {
    let way: [f32; 3] = std::array::from_fn(|k| l.to[k] - l.from[k]);
    let enters = |b: &Box3| {
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for k in 0..3 {
            let [mut a, mut z] = [b[0][k] - l.from[k], b[1][k] - l.from[k]];
            if way[k] == 0.0 {
                if a > 0.0 || z < 0.0 {
                    return None;
                }
                continue;
            }
            (a, z) = (a / way[k], z / way[k]);
            (from, to) = (from.max(a.min(z)), to.min(a.max(z)));
        }
        (from > 0.0 && from <= to).then_some(from)
    };
    let t = boxes.iter().filter_map(enters).reduce(f32::min)?;
    Some(std::array::from_fn(|k| l.from[k] + way[k] * t))
}

fn size_of(boxes: &[Box3]) -> Size {
    let end = |k: usize, i: usize, f: fn(f32, f32) -> f32| boxes.iter().map(|b| b[i][k]).reduce(f).unwrap() as i32;
    Size { min: [0, 1, 2].map(|k| end(k, 0, f32::min)), max: [0, 1, 2].map(|k| end(k, 1, f32::max)) }
}

fn feel(model: &str, boxes: &[Box3]) -> Found {
    let mut s = Scan::of(model, size_of(boxes)).unwrap();
    let mut n = 0;
    while let Some(l) = s.next() {
        s.take(hit(boxes, l));
        n += 1;
        assert!(n < 2_000, "{model}");
    }
    s.found()
}

fn b(x: [f32; 2], y: [f32; 2], z: [f32; 2]) -> Box3 {
    [[x[0], y[0], z[0]], [x[1], y[1], z[1]]]
}

/// A deep sofa: a base, a cushion, arms, a back and loose cushions before it.
fn deep() -> Vec<Box3> {
    vec![
        b([-115.0, 115.0], [-50.0, 50.0], [3.0, 30.0]),
        b([-95.0, 95.0], [-50.0, 30.0], [30.0, 47.0]),
        b([-115.0, -95.0], [-50.0, 50.0], [0.0, 62.0]),
        b([95.0, 115.0], [-50.0, 50.0], [0.0, 62.0]),
        b([-115.0, 115.0], [28.0, 50.0], [0.0, 80.0]),
        b([-90.0, 90.0], [8.0, 28.0], [47.0, 86.0]),
    ]
}

fn chair() -> Vec<Box3> {
    let leg = |x: f32, y: f32| b([x, x + 4.0], [y, y + 4.0], [0.0, 44.0]);
    vec![
        b([-23.0, 23.0], [-25.0, 22.0], [44.0, 48.0]),
        b([-23.0, 23.0], [20.0, 25.0], [48.0, 92.0]),
        leg(-23.0, -25.0),
        leg(19.0, -25.0),
        leg(-23.0, 21.0),
        leg(19.0, 21.0),
    ]
}

/// The side along the back, and one at the high x with its own back.
fn corner() -> Vec<Box3> {
    vec![
        b([-130.0, 130.0], [-90.0, 90.0], [1.0, 2.0]),
        b([-130.0, 130.0], [0.0, 90.0], [2.0, 44.0]),
        b([40.0, 130.0], [-90.0, 90.0], [2.0, 44.0]),
        b([-130.0, 130.0], [62.0, 90.0], [44.0, 82.0]),
        b([100.0, 130.0], [-90.0, 90.0], [44.0, 82.0]),
        b([-130.0, -112.0], [0.0, 90.0], [2.0, 60.0]),
    ]
}

/// Nobody's hips are in a back, nor too far from it; the feet go to the floor.
fn sits(found: &Found, high: i32) {
    for s in &found.spots {
        assert!((s.at[2] - high).abs() <= 2, "{s:?}");
        let r = s.room;
        if let Some([hips, shoulders]) = r.back {
            assert!(hips >= 18 && shoulders >= hips, "{s:?}");
        }
        assert!((16..=THIGH).contains(&r.front) && r.known == Known::Measured, "{s:?}");
    }
}

#[test]
fn a_deep_sofa_with_loose_cushions_seats_before_them_and_on_its_own() {
    let f = feel("prop_am_sofa_02a_3s", &deep());
    sits(&f, 47);
    assert_eq!(f.spots.len(), 3);
    for s in &f.spots {
        // The cushions begin at 8, and the seat at -50.
        assert!((s.at[1] + 12).abs() <= 1, "{s:?}");
        let face = s.at[1] + s.room.back.unwrap()[0];
        assert!((face - 8).abs() <= 1 && s.room.top >= 35, "{s:?}");
        let base = s.at[1] - s.room.base.unwrap();
        assert!((base + 50).abs() <= 1, "{s:?}");
    }
    assert!(f.spots[0].at[0] > 45 && f.spots[1].at[0].abs() <= 2 && f.spots[2].at[0] < -45);
    assert!(f.spots[0].moves == SOFA_LEFT && f.spots[2].moves == SOFA_RIGHT);
    assert!(f.hits > 300 && f.cast < 800 && f.profile.contains(&47) && f.profile.contains(&86), "{f:?}");
}

#[test]
fn an_armchair_is_sat_on_between_its_arms() {
    let boxes = [
        b([-22.0, 22.0], [-40.0, 20.0], [0.0, 43.0]),
        b([-42.0, -22.0], [-42.0, 42.0], [0.0, 60.0]),
        b([22.0, 42.0], [-42.0, 42.0], [0.0, 60.0]),
        b([-42.0, 42.0], [18.0, 42.0], [0.0, 85.0]),
    ];
    for model in ["prop_am_chair_arm_06a", "prop_am_sofa_03a_1s"] {
        let f = feel(model, &boxes);
        sits(&f, 43);
        let s = f.spots[0];
        assert!(f.spots.len() == 1 && s.at[0].abs() <= 2 && (s.at[1] + 2).abs() <= 1 && s.moves == ARMCHAIR, "{model} {s:?}");
    }
}

#[test]
fn a_chair_has_room_for_the_feet_under_it() {
    let f = feel("prop_am_chair_modern_01a", &chair());
    sits(&f, 48);
    let s = f.spots[0];
    // The back begins at 20.
    assert!(f.spots.len() == 1 && s.at[1].abs() <= 1 && s.room.base.is_none(), "{s:?}");
}

#[test]
fn a_stool_and_a_bench_without_a_back_are_sat_on_in_their_middle() {
    let f = feel("prop_am_chair_stool_01a", &[b([-18.0, 18.0], [-18.0, 18.0], [70.0, 75.0]), b([-3.0, 3.0], [-3.0, 3.0], [0.0, 70.0])]);
    let s = f.spots[0];
    assert!(s.at == [0, 0, 75] && s.room.back.is_none() && s.moves == STOOL, "{s:?}");
    let f = feel("prop_am_bench_wood_01a", &[b([-75.0, 75.0], [-20.0, 20.0], [40.0, 46.0])]);
    assert!(f.spots.len() == 2 && f.spots.iter().all(|s| s.at[1] == 0 && s.at[2] == 46 && s.room.back.is_none() && s.moves == BENCH_NO_BACK), "{f:?}");
}

#[test]
fn both_sides_of_a_corner_seat_each_its_own_way() {
    let f = feel("prop_am_sofa_corner_01a", &corner());
    sits(&f, 44);
    let (along, side): (Vec<&Spot>, Vec<&Spot>) = f.spots.iter().partition(|s| s.turn == 0);
    assert!(along.len() == 2 && side.len() == 1, "{f:?}");
    assert!(along.iter().all(|s| s.at[0] < 40 && s.at[1] + s.room.back.unwrap()[0] == 62), "{along:?}");
    // Looks to the low x, its back at 100.
    let s = side[0];
    assert!(s.turn == -90 && s.at[0] + s.room.back.unwrap()[0] == 100 && (-90..0).contains(&s.at[1]), "{s:?}");
    // The same one the other way round.
    let other: Vec<Box3> = corner().iter().map(|c| b([-c[1][0], -c[0][0]], [c[0][1], c[1][1]], [c[0][2], c[1][2]])).collect();
    let f = feel("prop_am_sofa_38a_l", &other);
    let s = f.spots.iter().find(|s| s.turn != 0).unwrap();
    assert!(s.turn == 90 && s.at[0] - s.room.back.unwrap()[0] == -100, "{s:?}");
    // Turned with the object: whoever looked to the low x looks to the low y.
    let item = Item { model: 0, at: [0, 0, 0], turn: 90 };
    let s = crate::act::stand(&item, vec![*side[0]])[0];
    assert!(s.turn == 0 && s.at[1] < 100 && s.at[1] > 50, "{s:?}");
}

#[test]
fn a_side_without_a_back_is_sat_on_at_its_end() {
    let boxes: Vec<Box3> = corner().into_iter().enumerate().filter(|(i, _)| *i != 4).map(|(_, b)| b).collect();
    let f = feel("prop_am_sofa_38a_l", &boxes);
    let s = f.spots.last().unwrap();
    assert!(f.spots.len() == 3 && s.turn == 0 && s.room.back.is_none() && s.at[1] < -40 && s.at[0] > 60, "{f:?}");
}

#[test]
fn a_bed_is_lain_on_below_its_head_at_its_own_height() {
    let bed = [b([-80.0, 80.0], [-100.0, 90.0], [0.0, 55.0]), b([-85.0, 85.0], [90.0, 110.0], [0.0, 110.0])];
    let f = feel("prop_am_bed_queen_01a", &bed);
    for s in &f.spots {
        assert!(s.at[2] == 55 && s.at[1] <= -5 && s.at[1] + s.room.back.unwrap()[0] <= 91 && s.at[1] > -50, "{s:?}");
    }
    assert_eq!(f.spots.len(), 2);
}

#[test]
fn what_cannot_be_felt_keeps_its_guess() {
    // No line meets it: few are cast.
    let size = Size { min: [-110, -48, 0], max: [110, 48, 85] };
    let mut s = Scan::of("prop_am_sofa_02a_3s", size).unwrap();
    while s.next().is_some() {
        s.take(None);
    }
    let f = s.found();
    assert!(f.hits == 0 && f.cast == VAIN && f.spots == own("prop_am_sofa_02a_3s", &size));
    // One box around all of it says nothing of its seat.
    let f = feel("prop_am_sofa_02a_3s", &[b([-110.0, 110.0], [-48.0, 48.0], [0.0, 85.0])]);
    assert!(f.hits > 100 && f.spots == own("prop_am_sofa_02a_3s", &size), "{f:?}");
}

#[test]
fn a_seat_told_by_its_object_is_not_felt() {
    let (model, size) = ("prop_am_chair_modern_01a", size_of(&chair()));
    let mut told = own(model, &size);
    assert!(Scan::with(model, size, told.clone()).is_some());
    told[0].room.known = Known::Stated;
    assert!(Scan::with(model, size, told).is_none());
}

#[test]
fn every_object_with_a_seat_can_be_felt_by_few_enough_lines() {
    for (key, model) in all_used() {
        let size = Size::guess_of(key);
        let item = Item { model: key, at: [0; 3], turn: 0 };
        let first = spots(&item, &size)[0];
        let scan = Scan::of(model, size);
        // Ours say where theirs are.
        assert_eq!(scan.is_some(), first.does.held() != Held::Floor && first.room.known != Known::Stated, "{model}");
        if let Some(s) = scan {
            assert!(s.xs.len() * s.ys.len() < 1_300, "{model}: {}", s.xs.len() * s.ys.len());
        }
    }
}
