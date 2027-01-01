//! A whole race between two players over a real server, from the room to the prize.

use super::acts::{both, join, me};
use super::stash::{Player, raw};
use super::wheels::asks;
use seventh_house::heist::{self, Kind, Lobby, Make, Ready};
use seventh_house::race::{self, Back, Class, Gate, Now as RaceNow, Paddock, Phase as Part, Pick, Setup, Track};
use std::time::Instant;

const OWN: u32 = 0x362C_337E;
/// Ana wins.
const SPEED: [f32; 2] = [75.0, 68.0];

fn now(p: &Player) -> Option<RaceNow> {
    p.shared.lock().unwrap().race.as_ref().and_then(|t| t.now.clone())
}

/// Around the gates, twice and a little more, as far as this from the grid.
fn along(track: &Track, far: f32, side: f32) -> [f32; 4] {
    let [x, y, z, _] = track.start;
    let way = [[x, y + 195.0], [x + 100.0, y + 195.0], [x + 100.0, y - 195.0], [x, y - 195.0]];
    let (mut from, mut left) = ([x, y], far);
    for to in way.iter().cycle() {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let long = dx.hypot(dy);
        if left <= long {
            let k = left / long;
            return [from[0] + dx * k + side * dy / long, from[1] + dy * k - side * dx / long, z, (-dx).atan2(dy)];
        }
        left -= long;
        from = *to;
    }
    unreachable!()
}

fn purse(p: &Player, number: u32) -> i64 {
    let all: Paddock = asks(p, number, race::HOME, &()).unwrap();
    all.money + all.bank
}

/// As [`super::stash`], on a new database.
#[test]
#[ignore]
fn a_race_over_a_server() {
    let lent = Class::Sedans.lent();
    let rented = Class::Sedans.rents()[1];
    let gate = |x: f32, y: f32, turn: f32| Gate { at: [x, y, 9.0], turn, wide: 16.0 };
    let south = std::f32::consts::PI;
    let track = Track {
        name: "La boucle".into(),
        start: [600.0, 600.0, 9.0, 0.0],
        gates: vec![gate(600.0, 780.0, 0.0), gate(700.0, 780.0, south), gate(700.0, 420.0, south), gate(600.0, 420.0, 0.0)],
        closed: true,
        laps: 3,
        prize: 10_000,
        ..Track::default()
    };
    let mut a = join("SEVENTH_TEST_ADMIN");
    a.until("an administrator", &mut |_| crate::homes::is_admin());
    raw(&a.shared, &a.tx, 920_001, race::TRACK_PUT, &track).unwrap();
    let mut b = join("SEVENTH_TEST_OTHER");
    for p in [&mut a, &mut b] {
        p.g.loaded_models.extend([lent, rented.id]);
    }
    let id = a.shared.lock().unwrap().playing.as_ref().map_or(0, |c| c.id);
    both(&mut a, &mut b, "their things", 15, &|a, _| a.m.things.is_settled(id));
    a.g.weapons.insert(OWN, 24);
    both(&mut a, &mut b, "told of a weapon", 15, &|a, _| a.m.things.owned(id).is_some_and(|t| t.weapons.contains_key(&OWN)));
    let from = [&a, &b].map(|p| p.g.coords[&me(p)]);
    let had = [purse(&a, 11), purse(&b, 11)];

    // The room, the cars, the start.
    let setup = Setup { track: Some(1), class: Class::Sedans, laps: 2, ..Setup::default() };
    let made: Lobby = asks(&a, 12, heist::MAKE, &Make { kind: Kind::Race, sides: vec![4], map: None, open: true, invite: false, race: Some(setup) }).unwrap();
    let room = made.mine.unwrap();
    assert!(made.tracks == 1 && room.kind == Kind::Race && room.race.as_ref().is_some_and(|r| r.track.as_deref() == Some("La boucle")), "{room:?}");
    let pit: Paddock = asks(&b, 13, race::CAR, &Pick::Rent { model: rented.id, card: true }).unwrap();
    assert!(pit.pick_class == Some(Class::Sedans) && pit.money + pit.bank == had[1], "nothing is paid yet");
    asks::<Lobby>(&b, 14, heist::JOIN, &heist::Join { room: room.id }).unwrap();
    for p in [&a, &b] {
        asks::<Lobby>(p, 15, heist::READY, &Ready { on: true }).unwrap();
    }
    asks::<Lobby>(&a, 16, heist::START, &serde_json::json!({})).unwrap();
    both(&mut a, &mut b, "the grid", 25, &|a, b| [a, b].iter().all(|p| now(p).is_some_and(|n| n.go.is_some()) && p.m.race.car().is_some_and(|c| p.g.frozen.contains(&c) && p.g.seated.get(&me(p)) == Some(&(c, -1)))));
    let cars = [&a, &b].map(|p| p.m.race.car().unwrap());
    assert_eq!([a.g.models[&cars[0]], b.g.models[&cars[1]]], [lent, rented.id]);
    assert_eq!(now(&a).unwrap().go, now(&b).unwrap().go, "one moment for all");
    let mut gone: [Option<u64>; 2] = [None; 2];

    // Each goes on by themselves, from when their own game let their car go.
    let begin = Instant::now();
    let mut seen = false;
    let mut backs = None;
    while ![&a, &b].iter().all(|p| now(p).is_some_and(|n| n.phase == Part::Over)) {
        assert!(begin.elapsed().as_secs() < 70, "{:?} {:?}", now(&a), now(&b));
        for (i, p) in [&mut a, &mut b].into_iter().enumerate() {
            let ms = crate::now_ms();
            if gone[i].is_none() && !p.g.frozen.contains(&cars[i]) {
                gone[i] = Some(ms);
                let net = p.shared.lock().unwrap();
                let late = i64::from(net.server_now(ms).unwrap().wrapping_sub(net.race.as_ref().unwrap().now.as_ref().unwrap().go.unwrap()) as i32);
                println!("racer {i} let go {late} ms after the moment");
                assert!((0..150).contains(&late), "{late}");
            }
            let far = gone[i].map(|since| (ms - since) as f32 * 0.001 * SPEED[i]);
            if let Some(far) = far.filter(|_| now(p).is_some_and(|n| n.phase != Part::Over)) {
                let [x, y, z, turn] = along(&track, far.min(2_500.0), [-2.1, 2.1][i]);
                for e in [cars[i], me(p)] {
                    p.g.coords.insert(e, [x, y, z + 0.5]);
                    p.g.headings.insert(e, turn);
                    p.g.velocities.insert(e, [-turn.sin() * SPEED[i], turn.cos() * SPEED[i], 0.0]);
                }
            }
        }
        both(&mut a, &mut b, "a step", 5, &{
            let once = std::cell::Cell::new(false);
            move |_: &Player, _: &Player| once.replace(true)
        });
        // The other's car is there too.
        seen |= b.m.cars.net_of(cars[1]).is_some_and(|net| a.m.cars.handle(net).is_some());
        if backs.is_none() && now(&b).is_some_and(|n| n.passed == 2) {
            let back: Back = asks(&b, 21, race::BACK, &()).unwrap();
            backs = Some(back.at);
        }
    }
    assert!(seen, "the cars of the others are shown");
    let at = backs.unwrap();
    assert!((at[0] - 700.0).abs() < 1.0 && (at[1] - 780.0).abs() < 1.0, "back at the second gate: {at:?}");
    let ends = [&a, &b].map(|p| now(p).unwrap().result.unwrap());
    println!("{ends:?}");
    assert_eq!([ends[0].place, ends[1].place], [Some(1), Some(2)]);
    assert_eq!([ends[0].money, ends[1].money], [3_500, 1_500]);
    // 2 laps of 980 m, the line 6 m ahead of the grid.
    for (end, speed) in ends.iter().zip(SPEED) {
        let ms = end.ms.unwrap() as f32;
        let right = (2.0 * 980.0 + 6.0) / speed * 1_000.0;
        println!("{ms} ms, {right:.0} by the speed");
        assert!((ms - right).abs() < 400.0, "{ms} {right}");
    }

    both(&mut a, &mut b, "over", 25, &|a, b| [a, b].iter().all(|p| p.shared.lock().unwrap().race.is_none() && !p.m.race.is_on()));
    for p in [&mut a, &mut b] {
        let who = me(p);
        p.g.seated.remove(&who);
    }
    both(&mut a, &mut b, "the cars are gone", 10, &|a, b| !a.g.existing.contains(&cars[0]) && !b.g.existing.contains(&cars[1]));
    both(&mut a, &mut b, "as before", 15, &|a, b| [a, b].iter().zip(from).all(|(p, f)| (0..2).all(|k| (p.g.coords[&me(p)][k] - f[k]).abs() < 2.0)));
    assert_eq!(a.g.weapons.get(&OWN), Some(&24), "what is theirs never left them");
    assert_eq!([purse(&a, 31), purse(&b, 31)], [had[0] + 3_500, had[1] + 1_500 - race::rent(rented.id).unwrap()]);
    let all: Paddock = asks(&a, 32, race::HOME, &()).unwrap();
    assert!(all.tracks[0].best.len() == 2 && all.tracks[0].best[0].name == "Ana" && all.tracks[0].mine.is_some(), "{:?}", all.tracks[0].best);
}
