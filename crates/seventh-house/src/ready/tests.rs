use std::fmt::Write;

use super::*;
use crate::catalogue::Place;
use crate::edit::closed::closed;

/// The catalogue's size, each model a little more or a little less than that, as they turn out to be.
fn varied(seed: u64, least: i32, most: i32) -> impl Fn(u64) -> Size {
    move |m| {
        let s = Size::guess_of(m);
        if crate::made::is_ours(m) {
            return s;
        }
        let by = |i: usize| {
            let h = (m ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)).rotate_left(17 * i as u32 + 7).wrapping_mul(0xD6E8_FEB8_6659_FD93);
            least + (h >> 40) as i32 % (most - least + 1)
        };
        let f = [by(0), by(1), by(2)];
        Size { min: [0, 1, 2].map(|i| s.min[i] * f[i] / 100), max: [0, 1, 2].map(|i| s.max[i] * f[i] / 100) }
    }
}

/// Those one is offered, and the garages of the buildings.
fn all() -> impl Iterator<Item = &'static Model> {
    MODELS.into_iter().chain(garages::ALL)
}

fn floors() -> impl Iterator<Item = (&'static Model, usize)> {
    all().flat_map(|m| (0..m.storeys()).map(move |n| (m, n)))
}

#[test]
fn each_can_be_kept_and_its_rooms_wear_what_they_should() {
    for m in all() {
        let p = m.plan(Size::guess_of);
        assert_eq!(p.check(), Ok(()), "{}", m.key);
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()), "{}", m.key);
        assert_eq!(crate::edit::stairs::fit(&p), Ok(()), "{}", m.key);
        assert_eq!(p.storeys(), m.storeys());
        for (n, f) in m.floors.iter().enumerate() {
            let s = p.storey(n).unwrap();
            let rooms = closed(&s.walls);
            assert_eq!(rooms.len(), f.rooms.len(), "{} {n}", m.key);
            assert!(s.rooms.iter().all(|r| rooms.iter().filter(|c| c.has(r.at.map(f64::from))).count() == 1), "{} {n}", m.key);
            assert_eq!(s.openings.len(), f.gaps.len(), "{} {n}: an opening is on no wall", m.key);
            let all = f.rooms.iter().flat_map(|r| [r.walls, r.floor, r.ceiling].into_iter().chain(r.but.iter().map(|b| b.1)).chain(r.rugs.iter().map(|g| g.1)));
            let leaves = f.gaps.iter().filter_map(|g| g.leaf);
            for name in all.chain(leaves).chain([f.steps]) {
                assert_eq!(crate::finish::get(finish(name)).name, name, "{} {n}", m.key);
            }
        }
    }
    let keys: BTreeSet<&str> = MODELS.iter().map(|m| m.key).collect();
    assert_eq!(keys.len(), MODELS.len());
    assert!(find("villa").is_some() && find("nowhere").is_none());
}

#[test]
fn without_furniture_one_gets_everywhere() {
    let mut wrong = String::new();
    for (m, n) in floors() {
        let walls = m.floors[n].walls();
        let way = m.way(n, &walls);
        let all = Rect::around(&walls.iter().flat_map(|w| [w.a, w.b]).map(|p| p.map(f64::from)).collect::<Vec<_>>());
        let lost = Walk::new(all, &way.solid, way.from, way.to).lost();
        if !lost.is_empty() {
            writeln!(wrong, "{} {n}: {lost:?}", m.key).unwrap();
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

#[test]
fn every_piece_is_in_the_catalogue_and_finds_its_place() {
    let mut wrong = String::new();
    for (m, n) in floors() {
        for (name, _) in m.floors[n].parts().flat_map(|(_, p)| p.pieces).filter(|p| !p.0.is_empty()) {
            if catalogue::find(model(name)).is_none() {
                writeln!(wrong, "{} {n}: no {name}", m.key).unwrap();
            }
        }
        let (_, left) = m.floor(n, &Size::guess_of);
        if !left.is_empty() {
            writeln!(wrong, "{} {n}: left out {left:?}", m.key).unwrap();
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

#[test]
fn whatever_the_true_sizes_nothing_is_in_a_wall_a_door_or_another_piece() {
    for (seed, least, most) in [(1, 75, 125), (2, 75, 125), (3, 55, 80), (4, 110, 160)] {
        let size = varied(seed, least, most);
        for m in all() {
            let p = m.plan(&size);
            assert_eq!(p.check(), Ok(()), "{} {seed}", m.key);
            for n in 0..p.storeys() {
                let s = p.storey(n).unwrap();
                let walls: Vec<Rect> = s.walls.iter().map(|w| Rect::around(&crate::edit::place::foot(w))).collect();
                let bodies: Vec<(Rect, f64, f64, &str)> = s.items.iter().map(|i| {
                    let b = Body { at: [f64::from(i.at[0]), f64::from(i.at[1])], z: f64::from(i.at[2]), turn: f64::from(i.turn), size: size(i.model) };
                    (Rect::of(&b), b.bottom(), b.top(), catalogue::find(i.model).unwrap().model)
                }).collect();
                for (i, a) in bodies.iter().enumerate() {
                    let near = Rect { low: a.0.low.map(|v| v + 2), high: a.0.high.map(|v| v - 2) };
                    assert!(a.1 > -1.5, "{} {n}: {} under the floor", m.key, a.3);
                    assert!(!walls.iter().any(|w| w.meets(&near)), "{} {n}: {} in a wall", m.key, a.3);
                    for b in &bodies[..i] {
                        let level = a.1 + 3.0 < b.2 && b.1 + 3.0 < a.2;
                        let seat = a.3.contains("chair") || b.3.contains("chair");
                        assert!(!level || seat || !near.meets(&b.0), "{} {n} {seed}: {} and {} in one place", m.key, a.3, b.3);
                    }
                }
            }
        }
    }
}

/// The player's own words: the gaps between the furniture were too narrow for the body.
#[test]
fn a_body_gets_to_every_room_and_every_seat_whatever_the_sizes() {
    for (seed, least, most) in [(0, 100, 100), (5, 80, 120), (6, 80, 120)] {
        let size = varied(seed, least, most);
        let mut lost = String::new();
        for (m, n) in floors() {
            let f = &m.floors[n];
            let walls = f.walls();
            let way = m.way(n, &walls);
            let (plan, left) = m.floor(n, &size);
            // As the game has it: from the plan, not from what the layout says of itself.
            let blocks: Vec<Block> = plan.items.iter().enumerate().filter_map(|(k, i)| {
                let b = Body { at: [f64::from(i.at[0]), f64::from(i.at[1])], z: f64::from(i.at[2]), turn: f64::from(i.turn), size: size(i.model) };
                let floor = catalogue::find(i.model).unwrap().place == Place::Floor;
                (b.bottom() < 5.0 && b.top() > LOW && floor).then(|| Block { piece: k, rect: Rect::of(&b), used: act::is_used(i.model) })
            }).collect();
            let all = Rect::around(&walls.iter().flat_map(|w| [w.a, w.b]).map(|p| p.map(f64::from)).collect::<Vec<_>>());
            let walk = Walk::new(all, &way.solid, way.from, way.to);
            assert_eq!(walk.in_the_way(&blocks, plan.items.len()), None, "{} {n} {seed}", m.key);
            let of: usize = f.parts().map(|(_, p)| p.pieces.len()).sum();
            if left.len() * 8 > of {
                writeln!(lost, "{} {n} {seed}: {} of {of} left out: {left:?}", m.key, left.len()).unwrap();
            }
        }
        assert!(lost.is_empty(), "\n{lost}");
    }
}

#[test]
fn a_piece_in_the_way_is_left_out_and_the_one_before_it_stays() {
    let wall = |a: Area| Rect::area(a);
    let around = [[-10, -10, 610, 0], [-10, 300, 610, 310], [-10, 0, 0, 300], [600, 0, 610, 300]].map(wall);
    let w = Walk::new(wall([0, 0, 600, 300]), &around, [60, 60], vec![[540, 60]]);
    let block = |piece: usize, a: Area, used: bool| Block { piece, rect: Rect::area(a), used };
    // One metre is left beside the first; the second closes it.
    let blocks = [block(0, [250, 100, 350, 300], false), block(2, [250, 0, 300, 20], false)];
    assert_eq!(w.in_the_way(&blocks[..1], 3), None);
    assert_eq!(w.in_the_way(&blocks, 3), Some(2));
    // A bed no one gets beside.
    let shut = [block(1, [400, 200, 420, 300], false), block(2, [430, 200, 590, 295], true), block(3, [425, 60, 590, 190], false)];
    assert_eq!(w.in_the_way(&shut[..2], 4), None);
    assert!(w.in_the_way(&shut, 4).is_some());
}

#[test]
fn one_can_sit_sleep_and_wash_in_each() {
    for m in MODELS {
        let p = m.plan(Size::guess_of);
        let does: Vec<String> = (0..p.storeys()).flat_map(|n| p.storey(n).unwrap().items).filter_map(|i| act::says(i.model)).collect();
        for what in ["asseoir", "douche"] {
            assert!(does.iter().any(|d| d.contains(what)), "{} {what}: {does:?}", m.key);
        }
        assert!(does.iter().any(|d| d.contains("dormir") || d.contains("allonger")), "{}: {does:?}", m.key);
    }
}

/// Closed, open and on its way, no leaf of a door goes into a piece.
#[test]
fn every_door_turns_clear_of_the_furniture() {
    let (mut n, mut hit) = (0, String::new());
    for (seed, least, most) in [(0, 100, 100), (5, 80, 120), (6, 80, 120)] {
        for m in all() {
            let size = varied(seed, least, most);
            let plan = m.plan(&size);
            for l in crate::shape::doors::build_hung(&plan, usize::MAX).1.leaves {
                n += 1;
                let foot = f64::from(l.hinge[2]) * 100.0 - f64::from(plan.base(l.storey));
                for i in plan.storey(l.storey).unwrap().items {
                    let b = Body { at: [f64::from(i.at[0]), f64::from(i.at[1])], z: f64::from(i.at[2]), turn: f64::from(i.turn), size: size(i.model) };
                    // Over a rug, under a lamp.
                    if b.top() < foot + 3.0 || b.bottom() > foot + f64::from(l.tall) * 100.0 {
                        continue;
                    }
                    let r = Rect::of(&b);
                    let into = (0..=18).flat_map(|o| (0..=20).map(move |f| (o as f32 / 18.0, f as f32 / 20.0))).find(|&(open, far)| {
                        let at = l.at(open, l.reach * far).map(|v| (v * 100.0).round() as i32);
                        (0..2).all(|k| (r.low[k] + 1..r.high[k]).contains(&at[k]))
                    });
                    if let Some((open, _)) = into {
                        writeln!(hit, "{} {} door {} at {open:.2}: {}", m.key, l.storey, l.door, catalogue::find(i.model).unwrap().name).unwrap();
                    }
                }
            }
        }
    }
    assert!(n > 60 && hit.is_empty(), "{n}\n{hit}");
}

/// A vehicle on its place: the largest, 2.4 m by 6.
fn parked([x, y, heading]: [i32; 3]) -> Rect {
    let b = Body { at: [f64::from(x), f64::from(y)], z: 0.0, turn: f64::from(heading), size: Size { min: [-120, -300, 0], max: [120, 300, 150] } };
    Rect::of(&b)
}

/// How far two rectangles are from each other along x.
fn beside(a: &Rect, b: &Rect) -> i32 {
    (a.low[0] - b.high[0]).max(b.low[0] - a.high[0])
}

/// The plan of a garage is never laid out again with the true sizes: it has to do with any.
#[test]
fn vehicles_have_their_place_in_each_garage_and_one_walks_around_them() {
    for (n, m) in garages::ALL.into_iter().enumerate() {
        let (p, places) = (garages::plan(n), garages::places(n));
        let bay = &crate::block::BAYS[n];
        assert_eq!((m.name, places.len()), (bay.name, bay.places));
        assert!(p.stashes.is_empty() && p.storeys() == 1 && !MODELS.iter().any(|o| o.key == m.key));
        let cars: Vec<Rect> = places.iter().map(|q| parked(*q)).collect();
        let walls = m.floors[0].walls();
        let room = m.floors[0].inside(&m.floors[0].rooms[0].parts[0], &walls);
        let entry = Rect::at(p.entry, 100);
        for (i, c) in cars.iter().enumerate() {
            assert!(places[i][2].rem_euclid(180) == 0, "the sides are to the east and to the west");
            assert!(room.holds(c) && c.low[0] - room.low[0] >= 90 && room.high[0] - c.high[0] >= 90, "{} {i}: {c:?} in {room:?}", m.key);
            assert!(c.low[1] - room.low[1] >= 150 && room.high[1] - c.high[1] >= 150, "{} {i}", m.key);
            assert!(!c.meets(&entry), "{} {i}", m.key);
            assert!(cars[..i].iter().all(|o| beside(o, c) >= 110), "{} {i}", m.key);
            // In front of its own door.
            let door = m.floors[0].gaps.iter().find(|g| g.kind == Hole::Door && g.at[0] == places[i][0]).unwrap();
            assert!(door.wide > c.long(0) && door.at[1] < c.low[1] && places[i][2] == 180, "{} {i}", m.key);
        }
        // No way out but the one the game gives: what fills the doors is as solid as the wall.
        let solids: Vec<crate::shape::Solid> = crate::shape::build(&p).parts.into_iter().flat_map(|q| q.solids).collect();
        for g in m.floors[0].gaps {
            assert!(g.kind != Hole::Arch && g.swing.is_none(), "{}", m.key);
            if g.kind == Hole::Door {
                assert_eq!(g.at[1], m.floors[0].rooms[0].parts[0].at[1], "to the south, where boxes are not turned");
                for x in [g.at[0] - g.wide / 2 + 5, g.at[0], g.at[0] + g.wide / 2 - 5] {
                    let q = [x as f32 / 100.0, g.at[1] as f32 / 100.0, 1.0];
                    assert!(solids.iter().any(|b| b.turn.abs() < 0.01 && (0..3).all(|i| (q[i] - b.centre[i]).abs() <= b.half[i])), "{} {x}", m.key);
                }
            }
        }
        let way = m.way(0, &walls);
        let whole = Rect::around(&walls.iter().flat_map(|w| [w.a, w.b]).map(|q| q.map(f64::from)).collect::<Vec<_>>());
        for (seed, least, most) in [(0, 75, 75), (0, 100, 100), (0, 125, 125), (7, 75, 125), (8, 75, 125)] {
            let size = varied(seed, least, most);
            let bodies: Vec<(Body, &str)> = p.items.iter().map(|i| {
                let b = Body { at: [f64::from(i.at[0]), f64::from(i.at[1])], z: f64::from(i.at[2]), turn: f64::from(i.turn), size: size(i.model) };
                (b, catalogue::find(i.model).unwrap().model)
            }).collect();
            for (i, (a, name)) in bodies.iter().enumerate() {
                let r = Rect::of(a);
                // A little into the wall at its back, and never through it.
                assert!(Rect::area([room.low[0] - 12, room.low[1] - 12, room.high[0] + 12, room.high[1] + 12]).holds(&r), "{}: {name} {most}", m.key);
                assert!(a.bottom() > OVER || !cars.iter().any(|c| c.meets(&r)), "{}: {name} {most} on a place", m.key);
                let met = bodies[..i].iter().find(|(b, _)| a.bottom() < b.top() && b.bottom() < a.top() && Rect::of(b).meets(&r));
                assert!(met.is_none(), "{} {most}: {name} and {}", m.key, met.unwrap().1);
            }
            // Where one stands to get in, on both sides.
            let mut to = way.to.clone();
            to.extend(cars.iter().flat_map(|c| [c.low[0] - 55, c.high[0] + 55].map(|x| [x, (c.low[1] + c.high[1]) / 2])));
            let solid: Vec<Rect> = way.solid.iter().chain(&cars).copied().collect();
            let blocks: Vec<Block> = bodies.iter().enumerate().filter(|(_, (b, _))| b.bottom() < OVER && b.top() > LOW).map(|(k, (b, name))| {
                Block { piece: k, rect: Rect::of(b), used: act::is_used(key(name)) }
            }).collect();
            let walk = Walk::new(whole, &solid, way.from, to);
            assert_eq!(walk.in_the_way(&blocks, bodies.len()).map(|k| bodies[k].1), None, "{} {most}", m.key);
        }
    }
}

/// `LARP_READY=<folder>`: the plans and the boxes, to draw them.
#[test]
fn they_are_written_down_to_be_looked_at() {
    let Some(to) = std::env::var_os("LARP_READY") else { return };
    for (m, n) in floors() {
        let (p, left) = m.floor(n, &Size::guess_of);
        let mut out = String::new();
        for w in &p.walls {
            writeln!(out, "wall|{}|{}|{}|{}|{}", w.a[0], w.a[1], w.b[0], w.b[1], w.thick).unwrap();
        }
        for g in m.floors[n].gaps {
            writeln!(out, "gap|{}|{}|{:?}|{}", g.at[0], g.at[1], g.kind, g.wide).unwrap();
        }
        for r in m.way(n, &p.walls).solid {
            writeln!(out, "solid|{}|{}|{}|{}", r.low[0], r.low[1], r.high[0], r.high[1]).unwrap();
        }
        for z in &p.zones {
            writeln!(out, "rug|{}|{}|{}|{}", z.points[0][0], z.points[0][1], z.points[2][0], z.points[2][1]).unwrap();
        }
        for s in &p.stashes {
            writeln!(out, "stash|{}|{}", s.at[0], s.at[1]).unwrap();
        }
        for l in &p.lights {
            writeln!(out, "light|{}|{}", l.at[0], l.at[1]).unwrap();
        }
        for i in &p.items {
            let b = Body { at: [f64::from(i.at[0]), f64::from(i.at[1])], z: f64::from(i.at[2]), turn: f64::from(i.turn), size: Size::guess_of(i.model) };
            let r = Rect::of(&b);
            writeln!(out, "item|{}|{}|{}|{}|{}|{}|{}", r.low[0], r.low[1], r.high[0], r.high[1], i.turn, i.at[2], &catalogue::find(i.model).unwrap().model[8..]).unwrap();
        }
        for c in garages::ALL.iter().position(|g| g.key == m.key).into_iter().flat_map(garages::places) {
            let r = parked(*c);
            writeln!(out, "car|{}|{}|{}|{}|{}", r.low[0], r.low[1], r.high[0], r.high[1], c[2]).unwrap();
        }
        writeln!(out, "entry|{}|{}|{}", m.entry[0], m.entry[1], m.facing).unwrap();
        writeln!(out, "left|{left:?}").unwrap();
        std::fs::write(std::path::Path::new(&to).join(format!("{}-{n}.txt", m.key)), out).unwrap();
    }
}

#[test]
fn a_kitchen_and_a_bathroom_have_what_they_are_for() {
    let mut n = [0, 0];
    for (m, k) in floors() {
        for r in m.floors[k].rooms {
            let has = |what: &str| r.parts.iter().flat_map(|p| p.pieces).any(|p| p.0.starts_with(what));
            let (kind, all): (usize, &[&str]) = match r.is {
                Use::Kitchen => (0, &["7th_kitchen_sink", "7th_kitchen_hob", "7th_kitchen_fridge"]),
                Use::Bathroom => (1, &["7th_bath_toilet", "7th_bath_shower"]),
                _ => continue,
            };
            n[kind] += 1;
            for what in all {
                assert!(has(what), "{} {k}: no {what}", m.key);
            }
        }
    }
    assert!(n[0] >= 6 && n[1] >= 15, "{n:?}");
}
