use std::fmt::Write;

use super::*;
use crate::catalogue::{self, Place};
use crate::edit::closed::closed;

/// The catalogue's size, each model a little more or a little less than that, as they turn out to be.
fn varied(seed: u64, least: i32, most: i32) -> impl Fn(u64) -> Size {
    move |m| {
        let s = Size::guess_of(m);
        let by = |i: usize| {
            let h = (m ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)).rotate_left(17 * i as u32 + 7).wrapping_mul(0xD6E8_FEB8_6659_FD93);
            least + (h >> 40) as i32 % (most - least + 1)
        };
        let f = [by(0), by(1), by(2)];
        Size { min: [0, 1, 2].map(|i| s.min[i] * f[i] / 100), max: [0, 1, 2].map(|i| s.max[i] * f[i] / 100) }
    }
}

fn floors() -> impl Iterator<Item = (&'static Model, usize)> {
    MODELS.iter().flat_map(|m| (0..m.storeys()).map(move |n| (*m, n)))
}

#[test]
fn each_can_be_kept_and_its_rooms_wear_what_they_should() {
    for m in MODELS {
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
            for name in all.chain([f.steps]) {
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
            if catalogue::find(key(&format!("prop_am_{name}"))).is_none() {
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
        for m in MODELS {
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
        writeln!(out, "left|{left:?}").unwrap();
        std::fs::write(std::path::Path::new(&to).join(format!("{}-{n}.txt", m.key)), out).unwrap();
    }
}
