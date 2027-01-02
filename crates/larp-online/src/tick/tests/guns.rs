use super::acts::me;
use super::stash::Player;
use super::*;
use crate::homes::page::{Desk, desk};
use seventh_proto::roster::Ask;
use std::time::{Duration, Instant};

const PISTOL: u32 = 0x362C_337E;
const PLAIN: [u32; 3] = [1, 2, 3];
const SIGHT: u32 = 9;

fn join(who: &str) -> Player {
    let who = std::env::var(who).unwrap_or_else(|_| panic!("{who}"));
    let (ticket, id) = who.trim().split_once(' ').unwrap();
    let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
    let cfg = Config { server, token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() };
    let (shared, tx) = crate::net::start(&cfg).unwrap();
    let mut g = world(&[]);
    g.loaded_models.extend([seventh_proto::wardrobe::MAN, seventh_proto::wardrobe::WOMAN]);
    g.parts_go_on = true;
    let mut p = Player { g, m: Machine::new(&cfg), shared, tx, told: String::new() };
    desk().ready = true;
    p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
    p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: id.parse().unwrap() } }).unwrap();
    p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
    p
}

/// In hand, as the game puts it together.
fn draw(p: &mut Player, thing: Entity, parts: &[u32]) {
    let who = me(p);
    p.g.in_hand = Some(PISTOL);
    p.g.things.insert(who, thing);
    p.g.made.insert(thing, parts.to_vec());
}

/// Each game a step in turn, until it is so.
fn both(a: &mut Player, b: &mut Player, what: &str, is: &mut dyn FnMut(&mut Player, &mut Player) -> bool) {
    let begin = Instant::now();
    while !is(a, b) {
        assert!(begin.elapsed() < Duration::from_secs(20), "{what}: {:?} {:?}", a.g.made, b.g.made);
        for p in [&mut *a, &mut *b] {
            let mut step = false;
            p.until("a step", &mut |_| std::mem::replace(&mut step, true));
        }
    }
}

/// A sight is fitted on a pistol: the other one's game puts it on the copy's, and a new arrival has
/// the pistol again with its sight. On a new database, as [`super::stash`].
#[test]
#[ignore]
fn a_fitted_weapon_over_a_server() {
    *desk() = Desk::new();
    let (mut ana, mut beto) = (join("SEVENTH_TEST_ADMIN"), join("SEVENTH_TEST_OTHER"));
    let begin = Instant::now();
    both(&mut ana, &mut beto, "the lists are read", &mut |_, _| begin.elapsed() > Duration::from_secs(4));
    ana.g.weapons.insert(PISTOL, 12);
    draw(&mut ana, [51, 0], &PLAIN);
    let mut copy = None;
    both(&mut ana, &mut beto, "a pistol in the copy's hand", &mut |_, b| {
        copy = b.g.copies_hold.iter().find(|c| *c.1 == PISTOL).map(|c| *c.0);
        copy.is_some()
    });
    beto.g.things.insert(copy.unwrap(), [61, 0]);
    beto.g.made.insert([61, 0], PLAIN.into());
    both(&mut ana, &mut beto, "its parts are told", &mut |_, b| b.shared.lock().unwrap().parts.values().any(|p| *p == (PISTOL, PLAIN.to_vec())));
    ana.g.made.insert([51, 0], vec![2, 3, SIGHT]);
    both(&mut ana, &mut beto, "the sight on the copy's", &mut |_, b| b.g.made[&[61, 0]] == [2, 3, SIGHT]);
    let begin = Instant::now();
    both(&mut ana, &mut beto, "it is kept", &mut |_, _| begin.elapsed() > Duration::from_secs(4));
    ana.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(500));

    let mut ana = join("SEVENTH_TEST_ADMIN");
    ana.until("the pistol is given back", &mut |p| p.g.weapons.contains_key(&PISTOL));
    draw(&mut ana, [52, 0], &PLAIN);
    ana.until("and its sight", &mut |p| p.g.made[&[52, 0]] == [2, 3, SIGHT]);
    for p in [&ana, &beto] {
        p.tx.send(Outgoing::Bye).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
}
