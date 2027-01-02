use super::*;
use seventh_house::plan::{Flight, Item, Stair};
use std::f32::consts::PI;

/// A ladder in the middle of the ground floor, a whole storey over it; one goes up it to the north.
fn plan() -> Plan {
    let mut plan = Plan::default();
    plan.stairs.push(Stair { at: [0, 200], turn: 0, flight: Flight::Straight, wide: 80, finish: 16, ladder: true });
    plan.put(1, Plan::default());
    plan
}

const FOOT: [f32; 2] = [0.0, 1.38];
const TOP: [f32; 2] = [0.0, 2.9];
const UP: f32 = 3.05;

fn at(p: [f32; 2], up: f32) -> [f32; 3] {
    [VOID[0] + p[0], VOID[1] + p[1], VOID[2] + up + BODY_M]
}

fn inside(plan: &Plan) -> Run {
    let mut r = Run::new(false);
    r.push(&Push::Inside { home: 4, shell: 7, rev: 2, as_: As::Visitor });
    let get = r.call(talk::SHELL_GET);
    let data = plan.write();
    r.answer(&get, &Piece { at: 0, of: data.len(), data: base64::encode(&data), rev: 2 });
    r.until("inside", |r| r.h.step == Step::In);
    r
}

fn go(r: &mut Run, to: [f32; 3]) {
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, to);
    r.frames(40);
}

fn offer() -> Option<String> {
    desk().offer.clone()
}

fn is_free(r: &Run) -> bool {
    let me = r.g.player.unwrap();
    !r.g.frozen.contains(&me) && !r.g.soft.contains(&me) && !r.h.is_at_rest() && !r.h.climbs()
}

/// Frames until it is free, its way on them.
fn climb(r: &mut Run) -> Vec<[f32; 3]> {
    let me = r.g.player.unwrap();
    let mut way = vec![r.g.coords[&me]];
    r.act();
    assert!(r.g.frozen.contains(&me) && r.g.soft.contains(&me) && r.h.climbs());
    while !is_free(r) {
        r.frame();
        way.push(r.g.coords[&me]);
        assert!(way.len() < 400, "it ends");
        assert!(offer().is_none() || is_free(r), "the key is for nothing else meanwhile");
    }
    way
}

#[test]
fn one_goes_up_a_ladder_and_down_again() {
    let mut r = inside(&plan());
    let me = r.g.player.unwrap();
    go(&mut r, at([0.5, 1.2], 0.0));
    assert_eq!(offer().as_deref(), Some("Monter"));
    let t = r.now;
    let way = climb(&mut r);
    assert!((1_100..2_200).contains(&(r.now - t)), "{}", r.now - t);
    assert!(near(r.g.coords[&me], at(TOP, UP)) < 0.01, "{:?}", r.g.coords[&me]);
    assert!(r.g.headings[&me].abs() < 0.01);
    assert!(way.windows(2).all(|w| near(w[0], w[1]) < 0.35 && w[1][2] >= w[0][2] - 0.07), "smoothly, and up");
    // Through the hole, never through the floor: 70 by 90 cm around the ladder.
    for q in way.iter().filter(|q| (VOID[2] + 2.8 - 0.8..VOID[2] + UP + 0.99).contains(&q[2])) {
        assert!((q[0] - VOID[0]).abs() < 0.3 && (q[1] - VOID[1] - 2.0).abs() < 0.4, "{q:?}");
    }
    r.frames(60);
    assert_eq!(offer().as_deref(), Some("Descendre"));
    let way = climb(&mut r);
    assert!(near(r.g.coords[&me], at(FOOT, 0.0)) < 0.01);
    assert!(way.windows(2).all(|w| near(w[0], w[1]) < 0.35 && w[1][2] <= w[0][2] + 0.07));
    r.frames(60);
    assert_eq!(offer().as_deref(), Some("Monter"));
}

#[test]
fn it_is_not_offered_from_afar_nor_from_the_other_floor_nor_when_someone_is_on_it() {
    let mut r = inside(&plan());
    go(&mut r, at([0.0, -0.2], 0.0));
    assert_eq!(offer(), None);
    go(&mut r, at([0.0, 2.9], 0.0));
    assert_eq!(offer(), None, "under the place above");
    go(&mut r, at(FOOT, 0.0));
    assert_eq!(offer().as_deref(), Some("Monter"));
    super::act::other(&mut r, 3, at([0.0, 1.85], 1.5));
    r.frames(3);
    assert_eq!(offer(), None);
    assert!(r.h.seats(at([0.0, 1.85], 1.5)), "its copy is held there");
    for free in [at(FOOT, 0.0), at(TOP, UP), at([2.0, 1.0], 1.5)] {
        assert!(!r.h.seats(free), "{free:?}");
    }
    // One home at a time.
    drop(r);
    // At no ladder the furniture is offered as before.
    let mut p = plan();
    p.items.push(Item { model: seventh_house::catalogue::key("prop_am_sofa_02a_3s"), at: [0, -250, 0], turn: 180 });
    let mut r = inside(&p);
    let me = r.g.player.unwrap();
    r.g.headings.insert(me, PI);
    go(&mut r, at([0.0, -1.3], 0.0));
    assert_eq!(offer().as_deref(), Some("S'asseoir"));
}

#[test]
fn whatever_interrupts_it_the_body_is_the_games_again() {
    // So many frames after the key, at the foot, half way and over the last steps.
    for frames in [2, 30, 55, 70] {
        for what in 0..5 {
            let mut r = inside(&plan());
            let me = r.g.player.unwrap();
            go(&mut r, at(FOOT, 0.0));
            r.act();
            r.frames(frames);
            if is_free(&r) {
                continue;
            }
            match what {
                0 => {
                    r.g.dead = true;
                    r.frame();
                }
                // Taken elsewhere.
                1 => {
                    r.g.coords.insert(me, [10.0, 20.0, 30.0]);
                    r.frame();
                    assert_eq!(r.g.coords[&me], [10.0, 20.0, 30.0]);
                }
                2 => r.h.go_out(&mut r.g, Some(me)),
                3 => r.h.let_go(&mut r.g),
                _ => {
                    r.h.step = Step::Entering { tries: 0, next: u64::MAX };
                    r.frame();
                    assert!(!r.h.climbs() && !r.g.soft.contains(&me));
                    continue;
                }
            }
            assert!(is_free(&r), "{what} after {frames}");
            if what == 2 || what == 3 {
                let q = r.g.coords[&me];
                assert!(near(q, at(FOOT, 0.0)) < 0.01 || near(q, at(TOP, UP)) < 0.01, "stands at an end: {q:?}");
            }
        }
    }
}
