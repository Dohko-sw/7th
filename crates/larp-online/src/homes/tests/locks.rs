//! The locks: of a home's own door, and of the world's doors on its grounds.

use super::*;
use crate::natives::MapDoor;
use seventh_house::talk::{Bolt, Bolted};

const GATE: u64 = 0xF812_AB5A_722A_B8AD;

fn door(id: u64, x: f32, y: f32) -> MapDoor {
    MapDoor { id, at: [x, y, 9.4], flags: 0 }
}

/// A member of the group on the grounds of its base, by a door of two leaves.
fn at_gate(bolts: bool) -> Run {
    let mut r = Run::new(false);
    r.g.map_doors = vec![door(GATE, 30.0, 5.0), door(2, 32.4, 5.0), door(3, 30.0, 9.5), door(4, 300.0, 5.0)];
    r.push(&Push::Homes(vec![Home { bolts, ..base() }]));
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [30.5, 4.0, 10.0]);
    r.frames(60);
    r
}

fn told(r: &mut Run, bolts: bool, doors: Vec<Bolted>) {
    r.push(&Push::Homes(vec![Home { bolts, doors, ..base() }]));
    r.frames(2);
}

fn pair(on: bool) -> Vec<Bolted> {
    vec![Bolted { id: GATE, on }, Bolted { id: 2, on }]
}

#[test]
fn one_of_the_group_locks_a_door_of_the_world_both_leaves_at_once() {
    let mut r = at_gate(true);
    assert_eq!(desk().offer.as_deref(), Some("Fermer à clé"));
    assert!(r.g.bolted.is_empty(), "nobody turned a key yet");
    r.act();
    let bolt = r.call(talk::BOLT);
    let asked: Bolt = serde_json::from_str(&bolt.body).unwrap();
    assert_eq!((asked.home, asked.on, asked.doors.iter().map(|l| l.id).collect::<Vec<_>>()), (4, true, vec![GATE, 2]));
    r.frame();
    assert_eq!(desk().offer, None, "until it is answered");
    r.answer(&bolt, &());
    told(&mut r, true, pair(true));
    assert_eq!(r.g.bolted, [(GATE, Some(true)), (2, Some(true))]);
    assert_eq!(desk().offer.as_deref(), Some("Ouvrir à clé"));
    r.act();
    let asked: Bolt = serde_json::from_str(&r.call(talk::BOLT).body).unwrap();
    assert!(!asked.on);
    told(&mut r, true, pair(false));
    assert_eq!(r.g.bolted[2..], [(GATE, Some(false)), (2, Some(false))]);
}

#[test]
fn the_others_find_it_locked_and_have_no_key() {
    let mut r = at_gate(false);
    told(&mut r, false, pair(true));
    assert_eq!(r.g.bolted.len(), 2);
    assert_eq!(desk().offer, None);
    // The game undoes it: said again, and not each time it is looked at.
    r.g.map_doors[0].flags = 0;
    r.frames(400);
    assert_eq!(r.g.bolted.len(), 3);
    r.frames(400);
    assert_eq!(r.g.bolted.len(), 3);
    // The base is nobody's any more: the doors are as the game has them.
    told(&mut r, false, vec![]);
    assert_eq!(r.g.bolted[3..], [(GATE, None), (2, None)]);
}

#[test]
fn a_door_the_game_keeps_locked_is_opened_by_the_group() {
    let mut r = at_gate(true);
    r.g.map_doors[2].flags = MapDoor::LOCKED | MapDoor::STILL;
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [30.0, 10.2, 10.0]);
    r.frames(60);
    // It is open for everyone, and theirs to lock.
    assert_eq!(r.g.bolted, [(3, Some(false))]);
    r.g.map_doors[2].flags = 0;
    r.frames(60);
    assert_eq!(desk().offer.as_deref(), Some("Fermer à clé"));
    r.g.coords.insert(me, [30.0, 14.0, 10.0]);
    r.frames(2);
    assert_eq!(desk().offer, None);
}

#[test]
fn what_the_game_keeps_closed_is_open_but_where_there_is_something_to_rob() {
    let mut r = Run::new(false);
    let shut = MapDoor::LOCKED | MapDoor::STILL;
    let bank = [-722.3, -176.6, 5.1];
    r.g.map_doors = vec![MapDoor { flags: shut, ..door(7, -660.0, -176.0) }, MapDoor { id: 8, at: bank, flags: shut }, door(9, -655.0, -176.0)];
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [-665.0, -176.0, 6.0]);
    r.push(&Push::Homes(vec![]));
    r.frames(60);
    assert_eq!(r.g.bolted, [(7, Some(false))], "no home is near, and none is needed");
    let me = r.g.player;
    r.h.leave(&mut r.g, me);
    assert_eq!(r.g.bolted[1..], [(7, None)]);
}

#[test]
fn a_house_of_the_map_is_told_at_its_door_and_has_no_way_in_of_ours() {
    let mut r = Run::new(false);
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [1.0, 0.0, 10.0]);
    r.push(&Push::Homes(vec![Home { shell: talk::NO_SHELL, rent: 90, rent_only: true, ..home(Owner::Free) }]));
    r.frames(3);
    assert_eq!(desk().offer.as_deref(), Some("Loft, à louer"));
    r.push(&Push::Homes(vec![Home { shell: talk::NO_SHELL, unlocked: true, ..home(Owner::Me) }]));
    r.frames(3);
    assert!(!desk().change, "its doors are locked one by one");
}

#[test]
fn the_doors_are_the_games_own_again_once_one_leaves() {
    let mut r = at_gate(true);
    told(&mut r, true, pair(true));
    let me = r.g.player;
    r.h.leave(&mut r.g, me);
    assert_eq!(r.g.bolted[2..], [(GATE, None), (2, None)]);
}

#[test]
fn an_owner_leaves_their_home_open_and_locks_it_at_the_door() {
    let mut r = Run::new(false);
    let me = r.g.player.unwrap();
    let at = |owner, unlocked| Push::Homes(vec![Home { unlocked, ..home(owner) }]);
    r.g.coords.insert(me, [1.0, 0.0, 10.0]);
    let press = |r: &mut Run| {
        desk().at_bell(&[], true);
        desk().at_bell(b"X", true);
        r.frame();
    };
    r.push(&at(Owner::Other, false));
    r.frames(3);
    assert!(!desk().change);
    press(&mut r);
    assert!(r.out.iter().all(|c| c.route != talk::LOCK));
    r.push(&at(Owner::Me, false));
    r.frames(3);
    assert!(desk().change);
    assert_eq!(desk().other, "Laisser ouvert à tous");
    press(&mut r);
    let lock = r.call(talk::LOCK);
    assert_eq!(serde_json::from_str::<talk::Lock>(&lock.body).unwrap(), talk::Lock { home: 4, on: false });
    r.answer(&lock, &());
    r.push(&at(Owner::Me, true));
    r.frames(3);
    assert_eq!(desk().other, "Fermer à clé");
    press(&mut r);
    assert!(serde_json::from_str::<talk::Lock>(&r.call(talk::LOCK).body).unwrap().on);
}

#[test]
fn the_door_of_a_flat_is_turned_by_whom_it_was_given_to() {
    let mut r = at_gate(true);
    let with = |mine: bool| {
        let mut h = Home { bolts: true, flats: vec![talk::Lot { n: 1, home: 9, who: Some("Bob".into()), mine }], ..base() };
        h.site.as_mut().unwrap().flats = vec![talk::Flat { n: 1, doors: vec![2], ..Default::default() }];
        h
    };
    // Someone else's flat: the leaf beside is not taken along, and its own door offers nothing.
    r.push(&Push::Homes(vec![with(false)]));
    r.frames(60);
    r.act();
    let asked: Bolt = serde_json::from_str(&r.call(talk::BOLT).body).unwrap();
    assert_eq!(asked.doors.iter().map(|l| l.id).collect::<Vec<_>>(), [GATE]);
    r.push(&Push::Homes(vec![with(false)]));
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [33.9, 5.0, 10.0]);
    r.frames(60);
    assert_eq!(desk().offer, None);
    r.push(&Push::Homes(vec![with(true)]));
    r.frames(2);
    assert_eq!(desk().offer.as_deref(), Some("Fermer à clé"));
}
