use super::super::act::{FEET, HEAD, HIPS};
use super::*;
use seventh_house::catalogue::key;
use seventh_house::plan::{Flight, Item, Stair};
use seventh_proto::{ENTITY_PLAYER, Pose};
use std::f32::consts::{FRAC_PI_2, PI};

const SOFA: &str = "prop_am_sofa_02a_3s";
const CHAIR: &str = "prop_am_chair_modern_01a";
const BED: &str = "prop_am_bed_queen_01a";
const SHOWER: &str = "prop_am_beach_shower_01a";
/// Before the sofa's middle seat, on the ground floor, in the plan's centimetres.
const BEFORE: [i32; 2] = [0, 70];

fn item(model: &str, at: [i32; 2], turn: i32) -> Item {
    assert!(catalogue::find(key(model)).is_some(), "{model}");
    Item { model: key(model), at: [at[0], at[1], 0], turn }
}

/// A sofa along the wall to the north, a bed to the west, a shower to the east, a chair above.
fn plan() -> Plan {
    let mut plan = Plan { items: vec![item(SOFA, [0, 200], 0), item(BED, [-250, 0], 0), item(SHOWER, [300, 0], 0)], ..Plan::default() };
    plan.stairs.push(Stair { at: [280, -250], turn: 90, flight: Flight::Half, wide: 80, finish: 5 });
    plan.put(1, Plan { items: vec![item(CHAIR, [0, 60], 180)], ..Plan::default() });
    plan
}

/// Where one stands on a storey, in the world.
fn stands(at: [i32; 2], up: f32) -> [f32; 3] {
    [VOID[0] + at[0] as f32 / 100.0, VOID[1] + at[1] as f32 / 100.0, VOID[2] + up + BODY_M]
}

/// In there, before the sofa and looking at it. Bones as those of someone who sits, whose hips are
/// not where the furniture is.
fn inside(plan: &Plan) -> Run {
    let mut r = Run::new(false);
    r.push(&Push::Inside { home: 4, shell: 7, rev: 2, as_: As::Visitor });
    let get = r.call(talk::SHELL_GET);
    let data = plan.write();
    r.answer(&get, &Piece { at: 0, of: data.len(), data: base64::encode(&data), rev: 2 });
    r.until("inside", |r| r.h.step == Step::In);
    r.g.standing = [(HIPS, [0.0, 0.0, 0.01]), (HEAD, [0.0, 0.0, 0.65]), (FEET[0], [-0.1, 0.0, -0.9]), (FEET[1], [0.1, 0.0, -0.9])].into();
    r.g.bones = [(HIPS, [0.1, -0.3, -0.3]), (HEAD, [0.1, -0.35, 0.35]), (FEET[0], [0.0, 0.2, -0.8]), (FEET[1], [0.2, 0.2, -0.8])].into();
    go(&mut r, BEFORE, 0.0, 0.0);
    r
}

fn go(r: &mut Run, at: [i32; 2], up: f32, heading: f32) {
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, stands(at, up));
    r.g.headings.insert(me, heading);
    r.frames(40);
}

fn offer() -> Option<String> {
    desk().offer.clone()
}

/// The body is the game's: it stands on its own, things stop it, and it plays nothing.
fn is_free(r: &Run) -> bool {
    let me = r.g.player.unwrap();
    !r.g.frozen.contains(&me) && !r.g.soft.contains(&me) && !r.g.scenarios.contains_key(&me) && !r.g.clips.contains(&me) && !r.h.is_at_rest()
}

fn other(r: &mut Run, net: u16, at: [f32; 3]) {
    let mut timeline = seventh_proto::Timeline::default();
    timeline.push(1, Pose { pos: at, ..Pose::default() });
    let view = crate::net::RemoteView {
        net,
        owner: net,
        kind: ENTITY_PLAYER,
        name: "Bob".into(),
        look: None,
        level: None,
        manner: Default::default(),
        model: None,
        seat: None,
        way: None,
        condition: None, paint: None, tow: None,
        dead: false,
        timeline,
        last_rx: 0,
    };
    r.net.remotes.insert(net, view);
}

fn press_change(r: &mut Run) {
    desk().at_bell(&[], true);
    desk().at_bell(b"X", true);
    r.frame();
}

#[test]
fn one_sits_on_a_sofa_changes_of_position_and_gets_up_where_they_stood() {
    let mut r = inside(&plan());
    let me = r.g.player.unwrap();
    assert_eq!(offer().as_deref(), Some("S'asseoir"));
    let stood = r.g.coords[&me];
    r.act();
    assert!(r.g.frozen.contains(&me) && r.g.soft.contains(&me) && r.h.is_at_rest());
    r.frames(400);
    assert_eq!(offer().as_deref(), Some("Se lever"));
    // The hips are over the seat, the body looks away from the sofa's back.
    let hips = r.g.bone(me, HIPS).unwrap();
    let up = hips[2] - VOID[2];
    assert!((hips[0] - stood[0]).abs() < 0.05 && (0.42..0.65).contains(&up) && hips[1] - VOID[1] > 1.5, "{hips:?}");
    assert!((r.g.headings[&me].abs() - PI).abs() < 0.01);
    assert!(r.h.seats(r.g.coords[&me]));
    let first = r.g.scenarios[&me].0;
    assert!(desk().change);
    press_change(&mut r);
    assert_ne!(r.g.scenarios[&me].0, first);
    r.frames(400);
    assert!(near(r.g.bone(me, HIPS).unwrap(), hips) < 0.06, "the other one is on the seat as well");
    r.act();
    assert_eq!(offer(), None, "on the way up");
    r.frames(80);
    assert!(is_free(&r) && near(r.g.coords[&me], stood) < 0.01);
    r.frames(2);
    assert_eq!(offer().as_deref(), Some("S'asseoir"));
}

#[test]
fn an_animation_that_turns_the_body_is_turned_back() {
    let mut r = inside(&plan());
    let me = r.g.player.unwrap();
    // It sits looking to its own right.
    r.g.bones = [(HIPS, [0.0, 0.0, -0.3]), (HEAD, [0.0, 0.0, 0.35]), (FEET[0], [0.5, 0.1, -0.8]), (FEET[1], [0.5, -0.1, -0.8])].into();
    r.act();
    r.frames(400);
    let (hips, foot) = (r.g.bone(me, HIPS).unwrap(), r.g.bone(me, FEET[0]).unwrap());
    assert!(hips[1] - foot[1] > 0.4, "the feet are before the sofa: {hips:?} {foot:?}");
}

#[test]
fn what_does_not_start_is_tried_another_way_and_then_given_up() {
    let mut r = inside(&plan());
    let me = r.g.player.unwrap();
    r.g.no_scenario = [true, false];
    r.act();
    r.frames(400);
    assert!(r.g.scenarios[&me].1.is_none(), "where the body is");
    r.act();
    r.frames(80);
    assert!(is_free(&r));
    // The clip that is known.
    let mut other = plan();
    other.items[0] = item(CHAIR, [0, 160], 0);
    drop(r);
    let mut r = inside(&other);
    r.g.no_scenario = [true, true];
    r.act();
    r.frames(700);
    assert!(r.g.clips.contains(&me) && offer().as_deref() == Some("Se lever"));
    r.act();
    r.frames(80);
    assert!(is_free(&r));
    // There is none for a bed.
    go(&mut r, [-130, 0], 0.0, FRAC_PI_2);
    assert_eq!(offer().as_deref(), Some("Dormir"));
    r.act();
    r.frames(700);
    assert!(is_free(&r));
}

#[test]
fn the_body_is_given_back_however_it_ends() {
    let ends: [(&str, fn(&mut Run)); 6] = [
        ("dies", |r| {
            // Death ends what it plays.
            r.g.dead = true;
            r.g.scenarios.clear();
        }),
        ("moved by the server", |r| assert!(r.h.takes([VOID[0], VOID[1], VOID[2], 0.0], r.now))),
        ("leaves", |r| {
            let me = r.g.player;
            r.h.go_out(&mut r.g, me);
        }),
        ("the world goes", |r| r.h.go_out(&mut r.g, None)),
        ("falls", |r| {
            let me = r.g.player.unwrap();
            r.g.coords.get_mut(&me).unwrap()[2] -= 40.0;
        }),
        ("the game stops it", |r| r.g.scenarios.clear()),
    ];
    for (what, end) in ends {
        for frames in [1, 20, 400] {
            let mut r = inside(&plan());
            r.act();
            r.frames(frames);
            assert!(r.h.is_at_rest(), "{what}");
            end(&mut r);
            r.frame();
            if what == "the game stops it" {
                r.g.no_scenario = [true, true];
                r.g.clips.clear();
                r.frames(700);
                if r.h.is_at_rest() {
                    // The last way there is, begun early enough.
                    assert!(frames < 400 && r.g.clips.contains(&r.g.player.unwrap()));
                    continue;
                }
            } else if r.h.away() {
                r.until("in again", |r| r.h.step == Step::In);
            }
            assert!(is_free(&r), "{what} after {frames}");
        }
    }
}

#[test]
fn a_place_is_one_players_only() {
    let mut r = inside(&plan());
    let me = r.g.player.unwrap();
    // Bob sits in the middle: the seat beside him is free, his is not.
    other(&mut r, 9, stands([0, 185], 0.0));
    go(&mut r, [40, 100], 0.0, 0.0);
    r.act();
    r.frames(400);
    let hips = r.g.bone(me, HIPS).unwrap();
    assert!((hips[0] - VOID[0]).abs() > 0.4, "{hips:?}");
    r.act();
    r.frames(80);
    for (n, x) in [(10, -65), (11, 65)] {
        other(&mut r, n, stands([x, 185], 0.0));
    }
    r.frames(2);
    assert_eq!(offer(), None);
    // Both at the same moment: who has been there longer stays.
    r.net.remotes.clear();
    r.net.my_id = Some(5);
    go(&mut r, BEFORE, 0.0, 0.0);
    for (net, stays) in [(9, true), (2, false)] {
        r.frames(2);
        r.act();
        r.frames(20);
        let at = r.g.coords[&me];
        other(&mut r, net, at);
        r.frames(90);
        assert_eq!(r.h.is_at_rest(), stays);
        r.net.remotes.clear();
        if stays {
            r.act();
            r.frames(80);
        }
    }
    assert!(is_free(&r));
}

#[test]
fn it_is_offered_on_its_storey_to_who_looks_at_it_with_no_wall_between() {
    let mut r = inside(&plan());
    let up = plan().base(1) as f32 / 100.0;
    go(&mut r, BEFORE, 0.0, PI);
    assert_eq!(offer(), None, "their back to it");
    go(&mut r, [0, 0], up, 0.0);
    assert_eq!(offer().as_deref(), Some("S'asseoir"), "the chair above");
    go(&mut r, [0, 100], up, 0.0);
    r.act();
    r.frames(400);
    let me = r.g.player.unwrap();
    let hips = r.g.bone(me, HIPS).unwrap()[2] - VOID[2] - up;
    assert!((0.4..0.65).contains(&hips), "{hips}");
    drop(r);
    let mut walled = plan();
    walled.walls.push(seventh_house::plan::Wall { a: [-400, 100], b: [400, 100], thick: 10, left: 0, right: 0, ..Default::default() });
    let r = inside(&walled);
    assert_eq!(offer(), None);
    drop(r);
}

#[test]
fn the_way_out_comes_before_a_seat() {
    let mut near_door = plan();
    near_door.items.push(item(CHAIR, [0, -200], 180));
    let mut r = inside(&near_door);
    go(&mut r, [0, -280], 0.0, 0.0);
    assert_eq!(offer().as_deref(), Some("Sortir"));
    r.act();
    assert!(!r.h.is_at_rest());
}

#[test]
fn a_bed_gives_strength_back_and_a_shower_washes() {
    let mut r = inside(&plan());
    let sits = r.g.bones.clone();
    r.g.facts.health = Some(0.5);
    // On the back, the head behind.
    r.g.bones = [(HIPS, [0.0, 0.0, -0.8]), (HEAD, [0.0, -0.7, -0.75]), (FEET[0], [0.1, 0.9, -0.85]), (FEET[1], [-0.1, 0.9, -0.85])].into();
    go(&mut r, [-130, 0], 0.0, FRAC_PI_2);
    r.act();
    r.frames(1_300);
    let me = r.g.player.unwrap();
    let health = r.g.facts.health.unwrap();
    assert!((0.53..0.6).contains(&health), "{health}");
    let (hips, head) = (r.g.bone(me, HIPS).unwrap(), r.g.bone(me, HEAD).unwrap());
    assert!(head[1] > hips[1] + 0.5, "the head is at the bed's: {hips:?} {head:?}");
    r.act();
    r.frames(80);
    assert!(is_free(&r));
    let health = r.g.facts.health;
    r.g.bones = sits;
    go(&mut r, [300, -60], 0.0, 0.0);
    assert_eq!(offer().as_deref(), Some("Prendre une douche"));
    r.act();
    r.frames(300);
    assert!(r.g.wet && r.g.washed == 1 && offer().as_deref() == Some("Sortir de la douche"));
    r.act();
    r.frames(80);
    assert!(is_free(&r) && !r.g.wet && r.g.facts.health == health);
}

#[test]
fn a_storage_before_a_sofa_comes_first_and_one_who_sits_is_left_alone() {
    let mut plan = plan();
    plan.stashes = vec![seventh_house::plan::Stash { at: BEFORE }];
    let mut r = inside(&plan);
    r.push(&Push::Homes(vec![home(Owner::Me)]));
    r.frames(4);
    assert_eq!(offer().as_deref(), Some("Ouvrir le stockage"));
    r.act();
    let got = r.call(talk::STASH);
    r.answer(&got, &talk::StashPage { home: 4, take: true, items: vec![], weapons: vec![], more: false });
    r.frames(4);
    assert_eq!(desk().mode(), Mode::Stash);
    assert_eq!(offer(), None, "nothing of the furniture behind the screen");
    r.page(0, FromPage::Close {});
    // Not one's own any more: the sofa is what is left.
    r.push(&Push::Homes(vec![home(Owner::Other)]));
    r.frames(4);
    assert_eq!(offer().as_deref(), Some("S'asseoir"));
    r.act();
    r.push(&Push::Homes(vec![home(Owner::Me)]));
    r.frames(200);
    assert_eq!(offer().as_deref(), Some("Se lever"));
}
