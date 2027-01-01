use super::stash::{Player, raw};
use super::wheels::asks;
use super::*;
use crate::homes::page::{Desk, desk};
use seventh_house::heist::{self, ARMS, Arena, Kind, Lobby, Make, Phase as Part, Play, Ready};
use seventh_proto::phone::Call;
use seventh_proto::roster::Ask;
use std::time::{Duration, Instant};

const OWN: u32 = 0x362C_337E;

pub(super) fn join(who: &str) -> Player {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let who = env(who);
    let (ticket, id) = who.trim().split_once(' ').unwrap();
    let cfg = Config { server: env("SEVENTH_TEST_SERVER"), token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() };
    *desk() = Desk::new();
    let (shared, tx) = crate::net::start(&cfg).unwrap();
    let mut g = world(&[]);
    g.bag = Some(Default::default());
    g.ground = Some(9.0);
    let mut p = Player { g, m: Machine::new(&cfg), shared, tx, told: String::new() };
    p.g.loaded_models.extend([seventh_proto::wardrobe::JASON, seventh_proto::wardrobe::LUCIA]);
    p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
    p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: id.parse().unwrap() } }).unwrap();
    p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
    p
}

pub(super) fn me(p: &Player) -> crate::natives::Entity {
    p.g.player.unwrap()
}

fn play(p: &Player) -> Option<Play> {
    p.shared.lock().unwrap().heist.clone().map(|t| Play::clone(&t.0))
}

fn heap(p: &Player) -> usize {
    p.m.heist.cash.there(&p.g)
}

/// Both games go on, turn by turn, until it is so.
pub(super) fn both(a: &mut Player, b: &mut Player, what: &str, most: u64, is: &dyn Fn(&Player, &Player) -> bool) {
    let begin = Instant::now();
    while !is(a, b) {
        assert!(begin.elapsed() < Duration::from_secs(most), "{what}: {:?}", a.shared.lock().unwrap().heist);
        for p in [&mut *a, &mut *b] {
            let mut once = false;
            p.until(what, &mut |_| std::mem::replace(&mut once, true));
        }
    }
}

fn map() -> Arena {
    let zone = vec![[500.0, 500.0, 9.0], [560.0, 500.0, 9.0], [560.0, 560.0, 9.0], [500.0, 560.0, 9.0]];
    Arena { name: "Le parking".into(), zone, attack: [510.0, 530.0, 9.0, 0.0], defence: [550.0, 530.0, 9.0, 0.0], money: 30_000, lasts: 60, ..Arena::default() }
}

/// An administrator and another player, and a map that is kept.
fn two(map: &Arena) -> (Player, Player) {
    let mut a = join("SEVENTH_TEST_ADMIN");
    a.until("an administrator", &mut |_| crate::homes::is_admin());
    raw(&a.shared, &a.tx, 910_001, heist::ARENA_PUT, map).unwrap();
    let b = join("SEVENTH_TEST_OTHER");
    (a, b)
}

/// One against one on the map, from the room to the game.
fn begins(a: &mut Player, b: &mut Player, kind: Kind) {
    let made: Lobby = asks(a, 2, heist::MAKE, &Make { kind, sides: vec![1, 1], map: Some(1), open: true, invite: false, race: None }).unwrap();
    let room = made.mine.unwrap();
    assert!(room.kind == kind && made.maps[0].plays.iter().any(|p| *p == (kind, 2)), "{room:?}");
    asks::<Lobby>(b, 3, heist::JOIN, &heist::Join { room: room.id }).unwrap();
    for (p, n) in [(&*a, 4), (&*b, 5)] {
        asks::<Lobby>(p, n, heist::READY, &Ready { on: true }).unwrap();
    }
    both(a, b, "a game", 25, &|a, b| play(a).is_some_and(|p| p.phase == Part::On) && play(b).is_some());
}

/// Two players fight each other on a map just drawn, until one has fallen for the fourth time; then
/// they are held by the wall, and have their own weapons back where they came from. As
/// [`super::stash`], on a new database.
#[test]
#[ignore]
fn a_battle_over_a_server() {
    let (mut a, mut b) = two(&map());
    let id = a.shared.lock().unwrap().playing.as_ref().map_or(0, |c| c.id);
    both(&mut a, &mut b, "their things", 15, &|a, _| a.m.things.is_settled(id));
    a.g.weapons.insert(OWN, 24);
    // Theirs by the server too, before anything is lent.
    both(&mut a, &mut b, "told of a weapon", 15, &|a, _| a.m.things.owned(id).is_some_and(|t| t.weapons.contains_key(&OWN)));
    let from = a.g.coords[&me(&a)];

    let no: Result<Lobby, String> = asks(&a, 1, heist::MAKE, &Make { kind: Kind::Heist, sides: vec![1, 1], map: Some(1), open: true, invite: false, race: None });
    assert!(no.is_err(), "no money on it: {no:?}");
    begins(&mut a, &mut b, Kind::Battle);
    let start = a.g.coords[&me(&a)];
    assert!((500.0..560.0).contains(&start[0]) && (500.0..560.0).contains(&start[1]), "{start:?}");
    both(&mut a, &mut b, "armed", 6, &|a, b| [a, b].iter().all(|p| ARMS.iter().all(|w| p.g.weapons.get(&w.0) == Some(&(w.1 as i32).min(100)) || p.g.weapons.get(&w.0) == Some(&(w.1 as i32)))));
    assert!(!a.g.weapons.contains_key(&OWN), "only what is lent");

    // Through the line on foot: back on this side of it at once.
    let who = me(&a);
    a.g.coords.insert(who, [500.0 - 0.6, 530.0, 10.0]);
    both(&mut a, &mut b, "held", 3, &|a, _| a.g.coords[&who][0] >= 500.0);

    for fall in 0..4 {
        b.g.dead = true;
        both(&mut a, &mut b, "down", 6, &|_, b| play(b).is_none_or(|p| p.back.is_some() || p.result.is_some()));
        b.g.dead = false;
        if fall < 3 {
            both(&mut a, &mut b, "back", 15, &|_, b| play(b).is_some_and(|p| p.back.is_none() && p.lives == Some(2 - fall)));
        }
    }
    both(&mut a, &mut b, "the end", 10, &|a, _| play(a).is_some_and(|p| p.result.as_ref().is_some_and(|r| r.won && r.mine == 30_000)));
    both(&mut a, &mut b, "over", 20, &|a, b| play(a).is_none() && play(b).is_none());
    both(&mut a, &mut b, "as before", 10, &|a, _| a.g.weapons.contains_key(&OWN) && ARMS.iter().all(|w| !a.g.weapons.contains_key(&w.0)));
    let at = a.g.coords[&who];
    assert!((0..2).all(|k| (at[k] - from[k]).abs() < 2.0), "{at:?}, not {from:?}");
}

/// Whoever attacks takes three bags of a real heap, learns of the way out, is let through the wall
/// there and keeps them; the other keeps what is left.
#[test]
#[ignore]
fn a_heist_over_a_server() {
    let map = Arena { loot: vec![[530.0, 530.0, 9.0]], outs: vec![[500.0, 505.0, 9.0]], ..map() };
    let (mut a, mut b) = two(&map);
    begins(&mut a, &mut b, Kind::Heist);
    if play(&a).unwrap().team != heist::ATTACK {
        std::mem::swap(&mut a, &mut b);
    }
    assert!(play(&a).unwrap().out.is_none() && play(&b).unwrap().team == heist::DEFENCE);
    let (thief, guard) = (me(&a), me(&b));
    a.g.coords.insert(thief, [531.0, 530.0, 10.0]);
    b.g.coords.insert(guard, [533.0, 530.0, 10.0]);
    both(&mut a, &mut b, "the heap is seen", 10, &|a, b| [a, b].iter().all(|p| heap(p) > 0));
    let whole = heap(&a);
    for n in 1..=3usize {
        let begin = Instant::now();
        // Where the server has them is a moment behind.
        while play(&a).unwrap().bags < n {
            assert!(begin.elapsed() < Duration::from_secs(8), "bag {n}: {:?}", play(&a));
            a.tx.send(Outgoing::Call(Call { number: heist::PLAY + n as u32, route: heist::GRAB.into(), body: "{}".into() })).unwrap();
            let next = Instant::now() + Duration::from_millis(1_100);
            both(&mut a, &mut b, "a bag", 3, &|a, _| Instant::now() >= next || play(a).is_some_and(|p| p.bags >= n));
        }
    }
    let p = play(&a).unwrap();
    assert!(p.mine == 22_500 && p.out == Some(map.outs[0]), "{p:?}");
    both(&mut a, &mut b, "a smaller heap", 5, &|a, b| [a, b].iter().all(|p| (1..whole).contains(&heap(p))));
    // The wall is open there.
    a.g.coords.insert(thief, [499.0, 505.0, 10.0]);
    both(&mut a, &mut b, "out", 8, &|a, _| play(a).is_some_and(|p| p.gone == 22_500));
    assert!(a.g.coords[&thief][0] < 500.0, "held at the way out: {:?}", a.g.coords[&thief]);
    both(&mut a, &mut b, "the end", 75, &|a, b| [a, b].iter().all(|p| play(p).is_some_and(|p| p.result.is_some())));
    let mine = |p: &Player| play(p).unwrap().result.unwrap().mine;
    assert_eq!((mine(&a), mine(&b)), (22_500, 7_500));
    both(&mut a, &mut b, "over", 20, &|a, b| play(a).is_none() && play(b).is_none());
    both(&mut a, &mut b, "no heap left", 5, &|a, b| [a, b].iter().all(|p| heap(p) == 0));
}
