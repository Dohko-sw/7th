use super::acts::{both, me};
use super::stash::{Player, raw};
use super::wheels::asks;
use crate::homes::page::desk;
use seventh_house::base64;
use seventh_house::block::{Block, Kind};
use seventh_house::estate::{self, Estate, Take};
use seventh_house::plan::{Opening, Plan, Wall};
use seventh_house::talk::{self, HomeEdit, Id, Lock, Put, Swing, VOID, What};

/// A wall from the south to the north, and a door in its middle: number 1.
fn two_rooms() -> Plan {
    let mut p = Plan::default();
    p.walls.push(Wall { a: [0, -400], b: [0, 400], thick: 10, ..Wall::default() });
    p.openings.push(Opening { wall: 4, at: 400, wide: 90, high: 210, swing: Some(0), ..Opening::default() });
    p
}

fn join(who: &str) -> Player {
    let mut p = super::acts::join(who);
    p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
    desk().ready = true;
    p
}

/// How far the door's leaf is turned in this game, in degrees, 90 closed and 180 open, and whether
/// one bumps into it.
fn leaf(p: &Player) -> Option<(i32, bool)> {
    let one = *p.m.homes.scene.as_ref()?.leaves().first()?;
    let at = one.at(0.0, 0.0);
    let is = |e: &&crate::natives::Entity| p.g.existing.contains(*e) && (0..3).all(|k| (p.g.coords[*e][k] - VOID[k] - at[k]).abs() < 1e-3);
    let e = p.g.placed.keys().find(is)?;
    Some((p.g.headings[e].round() as i32, p.g.placed[e]))
}

fn goes_in(p: &mut Player, number: u32, home: i64) {
    raw(&p.shared, &p.tx, number, talk::ENTER, &Id { id: home }).unwrap();
    p.until("inside", &mut |p| leaf(p).is_some_and(|l| l.1) && desk().busy.is_none() && p.g.coords[&me(p)][0] > VOID[0] - 500.0);
}

/// The key that uses things, before the door.
fn presses(p: &mut Player, offer: &str) {
    let ped = me(p);
    p.g.coords.insert(ped, [VOID[0] + 0.9, VOID[1], VOID[2] + 1.0]);
    p.g.headings.insert(ped, std::f32::consts::FRAC_PI_2);
    p.until(offer, &mut |_| desk().offer.as_deref() == Some(offer));
    for held in [false, true, false] {
        let _ = desk().act(held, b'E', true);
    }
    let mut frames = 0;
    p.until("a frame", &mut |_| (frames += 1, frames > 1).1);
}

/// Two players in one flat open and close its door and see the same; a third is in their own flat of
/// the same building, drawn on the same plan, whose door does not move. As [`super::stash`], on a
/// new database, with one more account in `SEVENTH_TEST_THIRD`.
#[test]
#[ignore]
fn doors_over_a_server() {
    let mut a = join("SEVENTH_TEST_ADMIN");
    a.until("an administrator", &mut |_| crate::homes::is_admin());
    let door = a.g.coords[&me(&a)];
    let data = two_rooms().write();
    let put = Put { what: What::Shell { id: 0, name: "Deux pièces".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    raw(&a.shared, &a.tx, 900_001, talk::PUT, &put).unwrap();
    let sold = Block { kinds: vec![Kind { shell: 1, price: 400 }], bays: vec![] };
    let home = HomeEdit { id: 0, shell: 0, door: [door[0], door[1], 9.0, 0.0], name: "Le Mirador".into(), about: String::new(), price: 0, base: Some(false), tier: None, site: None, rent: None, sale: None, block: Some(sold) };
    raw(&a.shared, &a.tx, 900_002, talk::HOME_PUT, &home).unwrap();
    let buys = |p: &Player, n: u32| {
        let mine: Estate = asks(p, n, estate::TAKE, &Take { id: 1, shell: 1, bay: 0, price: 400, card: true }).unwrap();
        mine.mine[0].is.id
    };
    let flat = buys(&a, 1);
    goes_in(&mut a, 900_003, flat);
    raw(&a.shared, &a.tx, 900_004, talk::LOCK, &Lock { home: flat, on: false }).unwrap();
    assert_eq!(leaf(&a), Some((180, true)), "open, as it is drawn");

    // Closed by the first before the second is there.
    presses(&mut a, "Fermer la porte");
    a.until("closed", &mut |p| leaf(p) == Some((90, true)));
    let mut b = join("SEVENTH_TEST_OTHER");
    goes_in(&mut b, 900_005, flat);
    assert_eq!(leaf(&b), Some((90, true)), "as it was left");
    let mut c = join("SEVENTH_TEST_THIRD");
    let own = buys(&c, 2);
    assert_ne!(own, flat);
    goes_in(&mut c, 900_006, own);
    assert_eq!(leaf(&c), Some((180, true)), "their own");

    // Opened by the second, closed by the first: each time for both.
    let begin = std::time::Instant::now();
    presses(&mut b, "Ouvrir la porte");
    both(&mut a, &mut b, "open for both", 5, &|a, b| leaf(a) == Some((180, true)) && leaf(b) == Some((180, true)));
    println!("open for both {} ms after the key", begin.elapsed().as_millis());
    presses(&mut a, "Fermer la porte");
    both(&mut a, &mut b, "closed for both", 5, &|a, b| leaf(a) == Some((90, true)) && leaf(b) == Some((90, true)));
    let mut frames = 0;
    c.until("frames", &mut |_| (frames += 1, frames > 30).1);
    assert_eq!(leaf(&c), Some((180, true)), "nobody moved theirs");

    // What is not a door, and from the street.
    let no = raw(&a.shared, &a.tx, 900_007, talk::SWING, &Swing { door: 9, open: true }).unwrap_err();
    assert_eq!(no, "cette porte ne bouge pas");
    raw(&c.shared, &c.tx, 900_008, talk::LEAVE, &()).unwrap();
    let no = raw(&c.shared, &c.tx, 900_009, talk::SWING, &Swing { door: 1, open: false }).unwrap_err();
    assert_eq!(no, "tu n'es pas dans un logement");

    // Everyone out, and in again: as it is drawn.
    for (p, n) in [(&mut a, 900_010), (&mut b, 900_011)] {
        raw(&p.shared, &p.tx, n, talk::LEAVE, &()).unwrap();
        p.until("outside", &mut |p| p.g.coords[&me(p)][0] < VOID[0] - 500.0 && leaf(p).is_none());
    }
    goes_in(&mut a, 900_012, flat);
    assert_eq!(leaf(&a), Some((180, true)));
}
