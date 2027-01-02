use super::*;
use seventh_house::catalogue::key;
use seventh_house::plan::{Item, Opening, Wall};
use seventh_house::talk::Swing;
use std::f32::consts::FRAC_PI_2;

/// A wall from the south to the north with a door in its middle, number 1; an armchair in the
/// other room, beside it.
fn plan() -> Plan {
    let mut p = Plan::default();
    p.walls.push(Wall { a: [0, -400], b: [0, 400], thick: 10, ..Wall::default() });
    p.openings.push(Opening { wall: 4, at: 400, wide: 90, high: 210, swing: Some(0), ..Opening::default() });
    p.items.push(Item { model: key("prop_am_chair_modern_01a"), at: [120, 130, 0], turn: 0 });
    p
}

fn inside(doors: Option<Vec<Swing>>) -> Run {
    let mut r = Run::new(false);
    if let Some(moved) = doors {
        r.push(&Push::Doors(moved));
    }
    r.push(&Push::Inside { home: 4, shell: 7, rev: 2, as_: As::Guest });
    let get = r.call(talk::SHELL_GET);
    let data = plan().write();
    r.answer(&get, &Piece { at: 0, of: data.len(), data: base64::encode(&data), rev: 2 });
    r.until("inside", |r| r.h.step == Step::In);
    r
}

fn go(r: &mut Run, x: f32, y: f32, heading: f32) {
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [VOID[0] + x, VOID[1] + y, VOID[2] + BODY_M]);
    r.g.headings.insert(me, heading);
    r.frames(40);
}

fn offer() -> Option<String> {
    desk().offer.clone()
}

/// The way the door's leaf goes, in degrees: 90 closed, 180 open.
fn way(r: &Run) -> Option<f32> {
    let one = r.h.scene.as_ref().unwrap().leaves().first()?;
    let at = one.at(0.0, 0.0);
    let is = |e: &&Entity| (0..3).all(|k| (r.g.coords[*e][k] - VOID[k] - at[k]).abs() < 1e-3);
    r.g.placed.keys().filter(|e| r.g.existing.contains(*e)).find(is).map(|e| r.g.headings[e])
}

#[test]
fn a_door_closes_and_opens_with_the_key_that_uses_things() {
    let mut r = inside(Some(vec![]));
    go(&mut r, 0.9, 0.0, FRAC_PI_2);
    assert_eq!(offer().as_deref(), Some("Fermer la porte"));
    assert!((way(&r).unwrap() - 180.0).abs() < 0.1);
    r.act();
    let ask = r.call(talk::SWING);
    assert_eq!(ask.body, r#"{"door":1,"open":false}"#);
    // At once, before the server says anything.
    r.frames(40);
    assert!((way(&r).unwrap() - 90.0).abs() < 0.1);
    assert_eq!(offer().as_deref(), Some("Ouvrir la porte"));
    r.push(&Push::Door(Swing { door: 1, open: false }));
    r.answer(&ask, &());
    r.frames(40);
    assert!((way(&r).unwrap() - 90.0).abs() < 0.1);
    // Someone else opens it.
    r.push(&Push::Door(Swing { door: 1, open: true }));
    r.frames(40);
    assert!((way(&r).unwrap() - 180.0).abs() < 0.1);
    // No: it goes back.
    r.act();
    r.frames(40);
    assert!((way(&r).unwrap() - 90.0).abs() < 0.1);
    let ask = r.call(talk::SWING);
    r.says(ask.number, false, "cette porte ne bouge pas".into());
    r.frames(40);
    assert!((way(&r).unwrap() - 180.0).abs() < 0.1);
    assert_eq!(offer().as_deref(), Some("Fermer la porte"));
    // Its back turned.
    go(&mut r, 0.9, 0.0, -FRAC_PI_2);
    assert_eq!(offer(), None);
}

#[test]
fn between_a_seat_and_a_door_the_one_looked_at_is_offered() {
    let mut r = inside(Some(vec![]));
    // Between the two: the chair to the north-east, the door to the south-west.
    go(&mut r, 0.7, 0.6, FRAC_PI_2 * 1.5);
    assert_eq!(offer().as_deref(), Some("Fermer la porte"));
    go(&mut r, 0.7, 0.6, -FRAC_PI_2 * 0.4);
    assert_eq!(offer().as_deref(), Some("S'asseoir"));
    r.act();
    r.frames(5);
    assert!(r.h.acts.is_on() && !r.out.iter().any(|c| c.route == talk::SWING));
}

#[test]
fn who_comes_later_sees_them_as_they_are() {
    let r = inside(Some(vec![Swing { door: 1, open: false }]));
    assert!((way(&r).unwrap() - 90.0).abs() < 0.1);
}

#[test]
fn with_a_server_from_before_the_doors_stand_open_and_nothing_is_offered() {
    let mut r = inside(None);
    go(&mut r, 0.9, 0.0, FRAC_PI_2);
    assert_eq!((offer(), way(&r)), (None, None));
    r.act();
    assert!(!r.out.iter().any(|c| c.route == talk::SWING));
}
