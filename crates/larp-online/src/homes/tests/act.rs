use super::super::act::{CHEST, FEET, HEAD, HIPS, NECK};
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
    plan.stairs.push(Stair { at: [280, -250], turn: 90, flight: Flight::Half, wide: 80, finish: 5, ladder: false });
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

pub(super) fn other(r: &mut Run, net: u16, at: [f32; 3]) {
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

fn ours(model: &str, at: [i32; 2], turn: i32) -> Item {
    let key = catalogue::all().iter().find(|o| o.model == model).unwrap().key;
    Item { model: key, at: [at[0], at[1], 0], turn }
}

#[test]
fn hands_are_washed_at_a_sink_of_ours_and_the_second_key_drinks_there() {
    let plan = Plan { items: vec![ours("7th_kitchen_sink_pale", [0, 200], 0)], ..Plan::default() };
    let mut r = inside(&plan);
    let me = r.g.player.unwrap();
    r.g.facts.health = Some(0.5);
    // Nothing of it is the game's to measure.
    go(&mut r, [0, 130], 0.0, 0.0);
    assert_eq!(offer().as_deref(), Some("Se laver les mains"));
    let second = Some(desk()).filter(|d| d.change).map(|d| d.other);
    assert_eq!(second, Some("Boire"));
    r.act();
    r.frames(100);
    assert!(r.g.frozen.contains(&me) && offer().as_deref() == Some("Arrêter") && !desk().change);
    // It is over by itself.
    r.frames(400);
    assert!(is_free(&r) && r.g.facts.health == Some(0.5));
    press_change(&mut r);
    r.frames(500);
    let health = r.g.facts.health.unwrap();
    assert!(is_free(&r) && (0.54..0.56).contains(&health), "one glass: {health}");
    // The game has no animation for it: it is done all the same.
    r.g.no_scenario = [true, true];
    press_change(&mut r);
    r.frames(700);
    assert!(is_free(&r) && r.g.facts.health.unwrap() > 0.58);
}

#[test]
fn one_sits_in_a_bath_with_ones_back_to_its_end_and_comes_out_clean() {
    let plan = Plan { items: vec![ours("7th_bath_tub", [0, 200], 0)], ..Plan::default() };
    let mut r = inside(&plan);
    let me = r.g.player.unwrap();
    // On the ground, the legs before the body.
    r.g.bones = [(HIPS, [0.0, 0.0, -0.85]), (HEAD, [0.0, -0.2, -0.1]), (FEET[0], [0.1, 0.9, -0.9]), (FEET[1], [-0.1, 0.9, -0.9])].into();
    go(&mut r, [-30, 125], 0.0, 0.0);
    assert_eq!(offer().as_deref(), Some("Prendre un bain"));
    r.act();
    r.frames(500);
    let (hips, foot) = (r.g.bone(me, HIPS).unwrap(), r.g.bone(me, FEET[0]).unwrap());
    assert!((hips[0] - VOID[0] + 0.42).abs() < 0.06 && (0.18..0.3).contains(&(hips[2] - VOID[2])), "{hips:?}");
    assert!(foot[0] > hips[0] + 0.8 && foot[0] - VOID[0] < 0.6, "the legs along the bath: {foot:?}");
    assert!(r.g.wet && r.g.washed == 1);
    r.act();
    r.frames(80);
    assert!(is_free(&r) && !r.g.wet);
}

/// What the objects are made of: boxes from their own point, in metres.
fn build(r: &mut Run, model: &str, boxes: &[[[f32; 3]; 2]]) {
    let end = |k: usize, i: usize, f: fn(f32, f32) -> f32| boxes.iter().map(|b| b[i][k]).reduce(f).unwrap();
    let size = ([0, 1, 2].map(|k| end(k, 0, f32::min)), [0, 1, 2].map(|k| end(k, 1, f32::max)));
    r.g.sizes.insert(key(model), size);
    r.g.built.insert(key(model), boxes.to_vec());
}

/// A deep sofa: a full base, a cushion 47 cm high, and loose ones that come far before its back.
const DEEP: [[[f32; 3]; 2]; 5] = [
    [[-1.15, -0.50, 0.03], [1.15, 0.50, 0.30]],
    [[-0.95, -0.50, 0.30], [0.95, 0.30, 0.47]],
    [[-1.15, 0.28, 0.0], [1.15, 0.50, 0.95]],
    [[-0.90, 0.08, 0.47], [0.90, 0.28, 0.98]],
    [[0.95, -0.50, 0.0], [1.15, 0.50, 0.62]],
];

/// Someone who leans back as they sit: their shoulders are 25 cm behind their hips, and their feet
/// under their knees.
fn leans(r: &mut Run) {
    r.g.bones = [
        (HIPS, [0.1, -0.3, -0.3]),
        (CHEST, [0.1, -0.5, 0.0]),
        (NECK, [0.1, -0.55, 0.15]),
        (HEAD, [0.1, -0.55, 0.30]),
        (FEET[0], [0.0, 0.05, -0.75]),
        (FEET[1], [0.2, 0.05, -0.75]),
    ]
    .into();
}

/// How far each bone is before the sofa's loose cushions, which look to the south.
fn before(r: &mut Run, face: f32, tag: u16) -> f32 {
    let me = r.g.player.unwrap();
    VOID[1] + face - r.g.bone(me, tag).unwrap()[1]
}

#[test]
fn nobody_sits_inside_a_deep_sofa_whatever_they_do_there() {
    let mut r = inside(&plan());
    build(&mut r, SOFA, &DEEP);
    r.frames(60);
    assert!(r.g.touches > 300 && r.g.touches < 2_000, "{}", r.g.touches);
    leans(&mut r);
    r.act();
    r.frames(400);
    let me = r.g.player.unwrap();
    // The cushions' face is at 2.08, the seat's edge at 1.50.
    let fits = |r: &mut Run| {
        assert!((r.g.bone(me, HIPS).unwrap()[2] - VOID[2] - 0.57).abs() < 0.04);
        // The head is over the cushions.
        let all = [HIPS, CHEST, NECK].map(|t| before(r, 2.08, t));
        assert!(all[0] > 0.13 && all[1] > 0.07 && all[2] > 0.04, "{all:?}");
        // The thighs are still on the seat.
        assert!(before(r, 1.50, HIPS) < -0.15, "{all:?}");
    };
    fits(&mut r);
    let first = r.g.coords[&me];
    assert!(r.h.seats(first), "others hold the copy there");
    // One who stands before it is not on it; one as far who is lower sits, moved forward.
    let stood = stands([0, 115], 0.0);
    assert!(!r.h.seats(stood) && r.h.seats([stood[0], stood[1], stood[2] - 0.3]));
    // Another position, whose body is elsewhere from its hips.
    press_change(&mut r);
    r.g.bones.insert(CHEST, [0.1, -0.48, 0.0]);
    r.frames(400);
    fits(&mut r);
    r.act();
    r.frames(80);
    assert!(is_free(&r));
    // The next time it is known at once.
    let cast = r.g.touches;
    r.frames(60);
    r.act();
    r.frames(20);
    assert!(r.g.touches == cast && near(r.g.coords[&me], first) < 0.05, "{:?} {first:?}", r.g.coords[&me]);
}

#[test]
fn feet_go_before_what_fills_the_room_under_a_seat_and_stay_under_a_chair() {
    let mut r = inside(&plan());
    build(&mut r, SOFA, &DEEP);
    r.g.bones.insert(FEET[0], [0.0, 0.02, -0.75]);
    r.g.bones.insert(FEET[1], [0.2, 0.02, -0.75]);
    r.frames(60);
    r.act();
    r.frames(400);
    let foot = before(&mut r, 1.50, FEET[0]);
    assert!(foot > 0.04, "{foot}");
    r.act();
    r.frames(80);
    let bones = r.g.bones.clone();
    drop(r);
    let mut other = plan();
    other.items[0] = item(CHAIR, [0, 160], 0);
    let mut r = inside(&other);
    r.g.bones = bones;
    let chair = [[[-0.23, -0.25, 0.42], [0.23, 0.25, 0.46]], [[-0.23, 0.20, 0.46], [0.23, 0.25, 0.9]], [[-0.23, -0.25, 0.0], [-0.20, -0.22, 0.42]]];
    build(&mut r, CHAIR, &chair);
    r.frames(60);
    r.act();
    r.frames(400);
    // 20 before the back, at 1.80: no further.
    let hips = before(&mut r, 1.80, HIPS);
    assert!((hips - 0.20).abs() < 0.04, "{hips}");
}

#[test]
fn a_seat_is_felt_at_once_by_who_sits_before_it_was_and_guessed_when_no_line_meets_it() {
    let mut r = inside(&plan());
    build(&mut r, SOFA, &DEEP);
    r.frame();
    r.frame();
    r.act();
    r.frames(400);
    let hips = before(&mut r, 2.08, HIPS);
    assert!(hips > 0.13, "{hips}");
    drop(r);
    let mut r = inside(&plan());
    build(&mut r, SOFA, &DEEP);
    r.g.built.clear();
    r.frames(1_200);
    assert!(r.g.touches < 600, "it is not asked for ever: {}", r.g.touches);
    assert_eq!(offer().as_deref(), Some("S'asseoir"));
    r.act();
    r.frames(400);
    let up = r.g.bone(r.g.player.unwrap(), HIPS).unwrap()[2] - VOID[2];
    assert!((0.48..0.62).contains(&up) && offer().as_deref() == Some("Se lever"), "{up}");
}

#[test]
fn who_leans_back_once_seated_is_moved_out_of_the_back_little_by_little() {
    let mut r = inside(&plan());
    build(&mut r, SOFA, &DEEP);
    r.frames(60);
    r.act();
    r.frames(400);
    let me = r.g.player.unwrap();
    let (was, hips) = (r.g.coords[&me], r.g.bones[&HIPS]);
    leans(&mut r);
    assert_eq!(hips, r.g.bones[&HIPS]);
    let mut last = was;
    for _ in 0..200 {
        r.frame();
        assert!(near(r.g.coords[&me], last) < 0.011, "no jump");
        last = r.g.coords[&me];
    }
    assert!(near(last, was) > 0.05 && before(&mut r, 2.08, NECK) > 0.03);
}

#[test]
fn the_other_side_of_a_corner_is_sat_on_facing_its_own_way() {
    const CORNER: &str = "prop_am_sofa_corner_01a";
    let mut other = plan();
    other.items[0] = item(CORNER, [0, 200], 0);
    let mut r = inside(&other);
    let boxes = [
        [[-1.3, 0.0, 0.0], [1.3, 0.9, 0.44]],
        [[0.4, -0.9, 0.0], [1.3, 0.9, 0.44]],
        [[-1.3, 0.62, 0.44], [1.3, 0.9, 0.82]],
        [[1.0, -0.9, 0.44], [1.3, 0.9, 0.82]],
    ];
    build(&mut r, CORNER, &boxes);
    go(&mut r, [-10, 155], 0.0, -FRAC_PI_2);
    r.frames(80);
    assert_eq!(offer().as_deref(), Some("S'asseoir"));
    r.act();
    r.frames(400);
    let me = r.g.player.unwrap();
    let (hips, foot) = (r.g.bone(me, HIPS).unwrap(), r.g.bone(me, FEET[0]).unwrap());
    // Its back is at 1.00, the seat's edge at 0.40.
    assert!((hips[0] - VOID[0] - 0.78).abs() < 0.06 && foot[0] - VOID[0] < 0.37, "{hips:?} {foot:?}");
}
