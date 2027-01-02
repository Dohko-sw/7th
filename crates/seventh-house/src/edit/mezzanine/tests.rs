use super::*;
use crate::edit::{Editor, Size};
use crate::page::{Do, Tool};
use crate::plan::{Item, Opening, Room, Stash, Wall};
use crate::ready::MODELS;

fn wall(a: [i32; 2], b: [i32; 2]) -> Wall {
    Wall { a, b, thick: 15, left: 0, right: 0, ..Default::default() }
}

/// Rooms by their corners, each wall once.
fn plan(rooms: &[&[[i32; 2]]], entry: [i32; 2]) -> Plan {
    let mut walls: Vec<Wall> = Vec::new();
    for r in rooms {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            if !walls.iter().any(|w| w.a == b && w.b == a) {
                walls.push(wall(a, b));
            }
        }
    }
    let mut p = Plan { walls, openings: Vec::new(), rooms: Vec::new(), lights: Vec::new(), entry, ..Plan::default() };
    let rooms = closed(&p.walls);
    p.rooms = rooms.iter().map(|c| Room { at: c.middle(), ..Plan::default().rooms[0].clone() }).collect();
    p
}

fn door(wall: usize, at: i32) -> Opening {
    Opening { wall, kind: Hole::Door, style: 0, at, wide: 90, sill: 0, high: 210, leaf: None, frame: None, swing: None, shut: false }
}

fn square(wide: i32, deep: i32) -> [[i32; 2]; 4] {
    [[0, 0], [wide, 0], [wide, deep], [0, deep]]
}

/// A dozen homes as players draw them.
fn simple() -> Vec<(&'static str, Plan)> {
    let mut doors = plan(&[&square(700, 600)], [350, 300]);
    doors.openings = (0..4).map(|w| door(w, doors.walls[w].length() as i32 / 2)).collect();
    let mut rooms = plan(&[&[[0, 0], [500, 0], [500, 300], [500, 500], [0, 500]], &[[500, 300], [500, 0], [900, 0], [900, 300]], &[[500, 500], [500, 300], [900, 300], [900, 500]]], [100, 100]);
    let to = |p: &Plan, a: [i32; 2], b: [i32; 2]| p.walls.iter().position(|w| w.a == a && w.b == b || w.a == b && w.b == a).unwrap();
    rooms.openings = vec![door(to(&rooms, [500, 0], [500, 300]), 150), door(to(&rooms, [500, 300], [500, 500]), 100)];
    let turned = |p: &[[i32; 2]], by: f64| p.iter().map(|q| geo::whole(geo::turned(geo::p(*q), by))).collect::<Vec<_>>();
    let mut windows = plan(&[&square(800, 500)], [400, 100]);
    windows.openings = (0..4).map(|w| Opening { kind: Hole::Window, sill: 90, high: 120, ..door(w, windows.walls[w].length() as i32 / 2) }).collect();
    let mut full = plan(&[&square(600, 600)], [300, 80]);
    full.items = (0..3).flat_map(|i| (0..3).map(move |j| Item { model: 1, at: [120 + i * 180, 200 + j * 150, 0], turn: 0 })).collect();
    let mut stash = plan(&[&square(600, 400)], [60, 60]);
    stash.stashes = vec![Stash { at: [540, 340] }, Stash { at: [540, 60] }];
    let low = Plan { height: 220, ..plan(&[&square(500, 500)], [250, 60]) };
    vec![
        ("the first square", Plan::default()),
        ("a small room", plan(&[&square(300, 320)], [60, 60])),
        ("a cupboard", plan(&[&square(180, 200)], [90, 100])),
        ("a corridor", plan(&[&square(1_000, 170)], [60, 85])),
        ("an L", plan(&[&[[0, 0], [900, 0], [900, 400], [400, 400], [400, 800], [0, 800]]], [800, 100])),
        ("a U", plan(&[&[[0, 0], [900, 0], [900, 700], [600, 700], [600, 300], [300, 300], [300, 700], [0, 700]]], [450, 150])),
        ("doors on all walls", doors),
        ("three rooms", rooms),
        ("turned by 30", plan(&[&turned(&square(700, 600), 30.0)], geo::whole(geo::turned([100.0, 100.0], 30.0)))),
        ("windows on all walls", windows),
        ("full", full),
        ("with storage", stash),
        ("low", low),
        ("eight sides", plan(&[&[[200, 0], [600, 0], [800, 200], [800, 600], [600, 800], [200, 800], [0, 600], [0, 200]]], [400, 100])),
    ]
}

fn ways(p: &Plan) -> Vec<Stair> {
    std::iter::once(&p.stairs).chain(p.above.iter().map(|s| &s.stairs)).flatten().copied().collect()
}

/// From where one comes in to the place before the last way up, and from its top to most of the
/// mezzanine, a body 64 cm wide at least.
fn walks(p: &Plan, sizes: &Sizes) -> Result<(), String> {
    for n in 0..p.storeys() - 1 {
        let (f, up) = (p.storey(n).unwrap(), p.storey(n + 1).unwrap());
        let rise = stairs::rise(&f);
        let from: Vec<P> = if n == 0 { vec![geo::p(p.entry)] } else { let b = p.storey(n - 1).unwrap(); b.stairs.iter().map(|s| landing(s, stairs::rise(&b))).collect() };
        let mut g = Ground::new(&f, PASSAGES[1]);
        p.wells(n).iter().for_each(|w| g.close(w));
        f.voids.iter().flat_map(Hollow::pieces).for_each(|v| g.close(&v));
        f.stairs.iter().for_each(|s| g.close(&solid(s, rise)));
        g.furnish(&f, sizes);
        let seen: Vec<Vec<bool>> = from.iter().filter_map(|q| g.at(*q, 80.0)).map(|c| g.from(c)).collect();
        let foot = f.stairs.iter().find(|s| g.at(feet(s, rise).0, 20.0).is_some_and(|c| seen.iter().any(|s| s[c])));
        let Some(s) = foot else { return Err(format!("nobody gets to the way up of storey {n}")) };
        let mut g = Ground::new(&up, PASSAGES[1]);
        p.wells(n + 1).iter().for_each(|w| g.close(w));
        up.voids.iter().flat_map(Hollow::pieces).for_each(|v| g.close(&v));
        let Some(c) = g.at(landing(s, rise), 20.0) else { return Err(format!("no floor at the top of storey {n}")) };
        if g.from(c).iter().filter(|c| **c).count() < 8 {
            return Err(format!("nowhere to go at the top of storey {n}"));
        }
    }
    Ok(())
}

/// What is asked for, all ways: made whole, or refused with a sentence and nothing changed.
fn all_ways(name: &str, house: &Plan) -> [bool; 4] {
    [(false, true), (true, true), (false, false), (true, false)].map(|(ladder, mezzanine)| {
        let name = format!("{name}, ladder {ladder}, mezzanine {mezzanine}");
        let mut e = Editor::new(house.clone());
        let before = e.plan().clone();
        e.command(Do::Storey { to: before.storeys() - 1 });
        let at = e.storey();
        e.chosen = None;
        e.command(Do::Up { ladder, mezzanine });
        let p = e.plan().clone();
        if p == before {
            let why = e.refused.clone().unwrap_or_else(|| panic!("{name}: nothing is said"));
            let most = before.storeys() >= crate::plan::MOST_STOREYS;
            assert!([NO_ROOM, NO_LADDER, SMALL].contains(&&*why) || most, "{name}: {why}");
            return false;
        }
        assert_eq!((e.refused.as_ref(), p.storeys(), e.storey()), (None, before.storeys() + 1, before.storeys()), "{name}");
        assert_eq!((p.check(), stairs::fit(&p), hollows::fit(&p, &e.sizes)), (Ok(()), Ok(()), Ok(())), "{name}");
        let had = ways(&before);
        let new: Vec<Stair> = ways(&p).into_iter().filter(|s| !had.contains(s)).collect();
        assert!(new.len() <= 1 && new.iter().all(|s| s.ladder == ladder), "{name}: {new:?}");
        assert!(new.len() == 1 || had.iter().any(|s| s.ladder == ladder), "{name}");
        let last = p.above.last().unwrap();
        assert_eq!(last.voids.len(), usize::from(mezzanine), "{name}");
        assert_eq!(e.chosen, mezzanine.then_some(Thing::Hollow { layer: Layer::Void, index: 0 }), "{name}");
        walks(&p, &e.sizes).unwrap_or_else(|why| panic!("{name}: {why}: {new:?} {:?}", last.voids));
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()), "{name}");
        // What is there can be changed on like any other.
        assert!(e.allowed(&e.plan).is_ok(), "{name}");
        e.command(Do::Undo);
        assert!(e.plan() == &before && e.storey() <= at.max(before.storeys() - 1), "{name}: one step back");
        e.command(Do::Redo);
        assert_eq!(e.plan(), &p, "{name}");
        true
    })
}

#[test]
fn simple_homes_have_their_mezzanine_or_a_sentence() {
    let mut said = String::new();
    for (name, p) in simple() {
        assert_eq!(p.check(), Ok(()), "{name}");
        let t = std::time::Instant::now();
        said += &format!("{name}: {:?} in {:?}\n", all_ways(name, &p), t.elapsed());
    }
    println!("{said}");
    let made = |name: &str| said.lines().find(|l| l.starts_with(name)).unwrap().contains("[true, true, true, true]");
    for name in ["the first square", "an L", "a U", "doors on all walls", "three rooms", "turned by 30", "windows on all walls", "low", "eight sides"] {
        assert!(made(name), "{said}");
    }
    let small = said.lines().find(|l| l.starts_with("a small room")).unwrap();
    assert!(small.contains("[false, true, ") , "a ladder fits where stairs do not\n{said}");
}

#[test]
fn ready_made_homes_have_their_mezzanine_or_a_sentence() {
    let mut said = String::new();
    let (mut ladders, mut with_stairs) = (0, 0);
    for m in MODELS {
        let t = std::time::Instant::now();
        let p = m.plan(Size::guess_of);
        let all = all_ways(m.key, &p);
        ladders += usize::from(all[1]);
        with_stairs += usize::from(all[0]);
        said += &format!("{} ({} storeys): {all:?} in {:?}\n", m.key, p.storeys(), t.elapsed());
    }
    println!("{said}");
    assert!(ladders >= 11 && with_stairs >= 6, "{said}");
}

#[test]
fn the_room_chosen_is_the_one_that_opens() {
    let three = simple().into_iter().find(|s| s.0 == "three rooms").unwrap().1;
    let mut e = Editor::new(three);
    for r in 0..e.closed.len() {
        let room = e.closed[r].clone();
        e.command(Do::Room { room: r });
        e.command(Do::Up { ladder: true, mezzanine: true });
        let Some(up) = e.plan().above.first() else {
            assert!([SMALL, NO_LADDER].contains(&e.refused.as_deref().unwrap()));
            continue;
        };
        assert!(up.voids[0].points.iter().all(|q| room.has(geo::p(*q)) || room.outline.iter().any(|c| geo::far(geo::p(*c), geo::p(*q)) < 20.0)), "{r}");
        assert!(room.has(geo::p(e.plan().stairs[0].at)), "{r}");
        e.command(Do::Undo);
    }
}

#[test]
fn a_lamp_over_what_opens_goes_up_with_its_light() {
    let lamp = crate::catalogue::all().iter().find(|o| o.place == Place::Ceiling && o.category == crate::catalogue::Category::Lighting).unwrap().key;
    let mut p = Plan::default();
    let item = |x: i32, y: i32| Item { model: lamp, at: [x, y, p.height], turn: 0 };
    p.items = vec![item(0, -300), item(0, 300), item(-300, 0), item(300, 0)];
    p.lights = p.items.iter().map(|i| crate::plan::Light { at: [i.at[0], i.at[1], p.height - 40], colour: [255; 3], power: 40, reach: 500 }).collect();
    let new = raised(&p, &Sizes::default(), None, Wanted { ladder: true, mezzanine: true }).unwrap();
    let void = new.above[0].voids[0].outline();
    let under = |i: &Item| holds(&void, [f64::from(i.at[0]), f64::from(i.at[1])]);
    assert!(new.items.iter().all(|i| !under(i)) && new.above[0].items.iter().all(under));
    assert_eq!((new.items.len() + new.above[0].items.len(), new.lights.len()), (4, new.items.len()));
    assert!(new.above[0].items.iter().all(|i| new.above[0].lights.iter().any(|l| lights(i, l))));
}

#[test]
fn a_storey_over_stairs_that_are_there_takes_them() {
    let mut e = Editor::new(Plan::default());
    e.command(Do::Up { ladder: false, mezzanine: false });
    let first = e.plan().clone();
    e.command(Do::StoreyRemove);
    assert_eq!((e.plan().storeys(), e.plan().stairs.len()), (1, 1));
    e.command(Do::Up { ladder: false, mezzanine: false });
    assert_eq!(e.plan(), &first, "no second flight");
    // And a mezzanine over that storey, with a ladder.
    e.command(Do::Tool { tool: Tool::Select });
    e.command(Do::Up { ladder: true, mezzanine: true });
    assert_eq!((e.plan().storeys(), e.storey(), e.refused.clone()), (3, 2, None));
    for _ in 0..3 {
        e.command(Do::Up { ladder: true, mezzanine: true });
    }
    assert_eq!(e.plan().storeys(), crate::plan::MOST_STOREYS);
    assert!(e.refused.is_some());
}
