//! Deliveries between two players of different groups over a real server: one stolen, one
//! delivered, one the server was stopped in. What is counted is what the server answers.

use super::acts::{both, join, me};
use super::stash::{Player, raw};
use super::wheels::asks;
use crate::natives::Entity;
use crate::net::Outgoing;
use seventh_house::base64;
use seventh_house::haul::{self, By, Now as Bar, Order, Pay, Sight, Step};
use seventh_house::loot::{Load, Loot, KG, TRAILER_RENT};
use seventh_house::plan::Plan;
use seventh_house::race::{self, Paddock};
use seventh_house::talk::{self, HomeEdit, Put, What};
use std::time::{Duration, Instant};

/// What the script gives Ana's group while the server is stopped, for the word "seed": the base with
/// this loot, this money, and the one drop point there is, this far north of the door. Beto has a
/// group of his own.
const BILLS: u32 = 3_000;
const GEMS: u32 = 50;
const BANK: i64 = 100_000;
const DROP_Y: f32 = 2_600.0;
const MPS: f32 = 90.0;
const VAN: Entity = [500, 0];

/// The server is stopped, changed or not, and started again.
fn restart(what: &str) {
    let ask = std::env::var("SEVENTH_TEST_STAGE").expect("SEVENTH_TEST_STAGE");
    std::fs::write(&ask, what).unwrap();
    let begin = Instant::now();
    while std::path::Path::new(&ask).exists() {
        assert!(begin.elapsed() < Duration::from_secs(20), "{what}: the server does not come back");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn bar(p: &Player) -> Option<Bar> {
    p.shared.lock().unwrap().haul.now.as_ref().map(|n| n.0.clone())
}

fn step(p: &Player) -> Option<Step> {
    bar(p).map(|n| n.step)
}

fn purse(p: &Player, number: u32) -> i64 {
    let all: Paddock = asks(p, number, race::HOME, &()).unwrap();
    all.money + all.bank
}

/// What the storage has, bills then stones, and the group's money.
fn stored(p: &Player, number: u32) -> ([u32; 2], i64) {
    let s: Sight = asks(p, number, haul::GET, &()).unwrap();
    let s = s.store.expect("at the storage");
    let n = |what: Loot| s.kinds.iter().find(|k| k.what == what).map_or(0, |k| k.n);
    ([n(Loot::Bills), n(Loot::Gem)], s.group.expect("a chief may spend"))
}

/// What is still to be loaded, and what the vehicles carry.
fn carried(p: &Player, number: u32) -> (i64, Vec<i64>) {
    let on = asks::<Sight>(p, number, haul::GET, &()).unwrap().on.expect("a delivery");
    (on.waits / KG, on.lots.iter().map(|l| l.grams / KG).collect())
}

fn order(load: &[(Loot, u32)], by: By) -> Order {
    Order { load: Load(load.iter().copied().collect()), by, pay: Pay::Group }
}

/// A vehicle with what hangs behind it, and who sits in it, `way` metres north of here.
fn place(p: &mut Player, at: [f32; 3], mps: f32) {
    let who = me(p);
    let Some(&(car, _)) = p.g.seated.get(&who) else { return };
    let behind = p.g.hitched.get(&car).copied();
    for (e, back) in [(Some(who), 0.0), (Some(car), 0.0), (behind, 9.5)] {
        let Some(e) = e else { continue };
        p.g.coords.insert(e, [at[0], at[1] - back, at[2]]);
        p.g.rotations.insert(e, [0.0; 3]);
        p.g.headings.insert(e, 0.0);
        p.g.velocities.insert(e, [0.0, mps, 0.0]);
    }
}

/// `who` drives north as far as `to`, and stops there.
fn drive(a: &mut Player, b: &mut Player, second: bool, to: f32) {
    let begin = Instant::now();
    let from = { let p = if second { &*b } else { &*a }; p.g.coords[&me(p)] };
    loop {
        let y = (from[1] + begin.elapsed().as_secs_f32() * MPS).min(to);
        let p = if second { &mut *b } else { &mut *a };
        place(p, [from[0], y, from[2]], if y < to { MPS } else { 0.0 });
        frames(a, b, 1);
        if y >= to {
            return;
        }
    }
}

fn frames(a: &mut Player, b: &mut Player, n: u32) {
    for _ in 0..n {
        let once = std::cell::Cell::new(false);
        both(a, b, "a step", 5, &move |_, _| once.replace(true));
    }
}

fn rest(a: &mut Player, b: &mut Player, ms: u64) {
    let begin = Instant::now();
    both(a, b, "a while", 200, &move |_, _| begin.elapsed() > Duration::from_millis(ms));
}

/// Ana's truck is made, with its trailer, and she is at its wheel.
fn boards(a: &mut Player, b: &mut Player) -> [Entity; 2] {
    both(a, b, "a truck", 40, &|a, _| step(a) == Some(Step::Board) && !a.g.hitched.is_empty());
    let (&truck, &trailer) = a.g.hitched.iter().next().unwrap();
    a.g.seated.insert(me(a), (truck, -1));
    let at = a.g.coords[&truck];
    place(a, at, 0.0);
    both(a, b, "loaded", 20, &|a, _| step(a) == Some(Step::Drive));
    [truck, trailer]
}

/// As [`super::stash`], on a new database; the script restarts the server when it is asked to.
#[test]
#[ignore]
fn deliveries_over_a_server() {
    let mut a = join("SEVENTH_TEST_ADMIN");
    a.until("an administrator", &mut |_| crate::homes::is_admin());
    let door = a.g.coords[&me(&a)];
    let data = Plan::default().write();
    let put = Put { what: What::Shell { id: 0, name: "Entrepôt".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    raw(&a.shared, &a.tx, 930_001, talk::PUT, &put).unwrap();
    let home = HomeEdit { id: 0, shell: 1, door: [door[0], door[1], 9.0, 0.0], name: "Le Phare".into(), about: String::new(), price: 500, base: Some(true), tier: None, site: None, rent: None, sale: None, block: None };
    raw(&a.shared, &a.tx, 930_002, talk::HOME_PUT, &home).unwrap();
    a.tx.send(Outgoing::Bye).unwrap();
    restart("seed");

    let mut a = join("SEVENTH_TEST_ADMIN");
    let mut b = join("SEVENTH_TEST_OTHER");
    let models = [haul::truck(0), haul::truck(1), haul::truck(2), haul::trailer(0), haul::trailer(1)];
    let (van, room) = seventh_house::vehicles::all().into_iter().map(|v| (v.0, seventh_house::loot::trunk(v.0))).find(|v| v.1 >= 500 * KG).unwrap();
    for p in [&mut a, &mut b] {
        p.g.loaded_models.extend(models);
        p.g.loaded_models.insert(van);
        let who = me(p);
        p.g.rotations.insert(who, [0.0; 3]);
    }
    let b_me = me(&b);
    b.g.coords.insert(b_me, [door[0] + 30.0, door[1] + 300.0, door[2]]);
    rest(&mut a, &mut b, 2_000);
    let b_had = purse(&b, 10);
    let a_had = purse(&a, 10);
    assert_eq!(stored(&a, 11), ([BILLS, GEMS], BANK));
    assert!(asks::<Sight>(&b, 11, haul::GET, &()).unwrap().store.is_none());

    // One by truck, paid by the group: 2 000 bills.
    let first = [(Loot::Bills, 2_000)];
    let s: Sight = asks(&a, 12, haul::MAKE, &order(&first, By::Truck)).unwrap();
    assert_eq!(s.on.unwrap().waits, 2_000 * KG);
    assert_eq!(stored(&a, 13), ([BILLS, GEMS], BANK - TRAILER_RENT), "nothing leaves before it is loaded");
    let made = Instant::now();
    boards(&mut a, &mut b);
    println!("made and loaded in {:?}", made.elapsed());
    let left = Instant::now();
    assert_eq!(carried(&a, 14), (0, vec![2_000]));
    let n = bar(&a).unwrap();
    let worth = n.value;
    assert!(n.at.is_some_and(|at| (at[1] - door[1] - DROP_Y).abs() < 1.0) && !n.thief, "{n:?}");
    drive(&mut a, &mut b, false, door[1] + 700.0);
    assert!(b.shared.lock().unwrap().haul.signs.is_empty(), "nobody knows yet");
    both(&mut a, &mut b, "seen on his map", 70, &|_, b| !b.shared.lock().unwrap().haul.signs.is_empty());
    let sign = b.shared.lock().unwrap().haul.signs[0].clone();
    println!("seen {:?} after it left, at {:?}", left.elapsed(), sign.at);
    assert!(left.elapsed().as_millis() as u64 + 2_000 > haul::HIDDEN_MS && !sign.own && (sign.at[1] - door[1] - 700.0).abs() < 15.0);

    // Beto comes, sees the same truck and trailer, and takes them.
    b.g.coords.insert(b_me, [sign.at[0] + 4.0, sign.at[1], sign.at[2]]);
    let nets = {
        let (&t, &r) = a.g.hitched.iter().next().unwrap();
        [t, r].map(|e| a.m.cars.net_of(e).unwrap())
    };
    both(&mut a, &mut b, "both there for him", 15, &|_, b| nets.iter().all(|n| b.m.cars.handle(*n).is_some()));
    let [truck, trailer] = nets.map(|n| b.m.cars.handle(n).unwrap());
    rest(&mut a, &mut b, 1_500);
    let apart = b.g.coords[&truck][1] - b.g.coords[&trailer][1];
    assert!((apart - 9.5).abs() < 0.5 && b.g.hitched.is_empty(), "as she has it: {apart}");
    assert_eq!(bar(&b), None, "where it goes is not told to him");
    assert!(bar(&a).unwrap().near >= 1);
    // On the move too, the trailer stays at its place behind.
    let begin = Instant::now();
    let (from, mut worst) = (a.g.coords[&me(&a)], 0.0f32);
    let (mut last, mut seen, mut off) = (Instant::now(), 0, 0);
    while begin.elapsed() < Duration::from_secs(4) {
        let y = from[1] + begin.elapsed().as_secs_f32() * 25.0;
        place(&mut a, [from[0], y, from[2]], 25.0);
        frames(&mut a, &mut b, 1);
        b.g.coords.insert(b_me, [from[0] + 4.0, y, from[2]]);
        // His game rolls them at the speed they were given, as the real one does.
        let dt = std::mem::replace(&mut last, Instant::now()).elapsed().as_secs_f32();
        for e in [truck, trailer] {
            let v = b.g.velocities.get(&e).copied().unwrap_or_default();
            let at = b.g.coords.get_mut(&e).unwrap();
            (0..3).for_each(|k| at[k] += v[k] * dt);
        }
        if begin.elapsed() > Duration::from_secs(1) {
            let d = (b.g.coords[&truck][1] - b.g.coords[&trailer][1] - 9.5).abs();
            (worst, seen, off) = (worst.max(d), seen + 1, off + u32::from(d > 0.6));
        }
    }
    println!("at 25 m/s the trailer is off by {worst:.2} m at most, {off} frame(s) of {seen} too far");
    assert!(worst < 0.6, "{worst}");
    let at = a.g.coords[&me(&a)];
    place(&mut a, at, 0.0);
    rest(&mut a, &mut b, 500);
    let a_me = me(&a);
    a.g.seated.remove(&a_me);
    a.g.coords.insert(a_me, [at[0] - 5.0, at[1], at[2]]);
    b.g.seated.insert(b_me, (truck, -1));
    both(&mut a, &mut b, "his", 15, &|_, b| b.g.hitched.get(&truck) == Some(&trailer) && b.m.cars.is_mine(truck) && b.m.cars.is_mine(trailer));
    both(&mut a, &mut b, "a thief", 10, &|a, b| bar(b).is_some_and(|n| n.thief && n.at.is_some()) && step(a) == Some(Step::Fetch));
    drive(&mut a, &mut b, true, door[1] + DROP_Y);
    both(&mut a, &mut b, "delivered", 15, &|a, b| bar(b).is_none() && bar(a).is_none());
    rest(&mut a, &mut b, 500);
    assert_eq!(purse(&b, 20) - b_had, worth, "the thief is paid");
    println!("stolen: {worth} to Beto");

    // One in her own van, delivered by herself.
    b.g.seated.remove(&b_me);
    b.g.coords.insert(b_me, [door[0] + 30.0, door[1] + 1_500.0, door[2]]);
    a.g.add_vehicle(VAN, van, [door[0], door[1] + 6.0, door[2]]);
    a.g.rotations.insert(VAN, [0.0; 3]);
    a.g.coords.insert(a_me, [door[0], door[1] + 6.0, door[2]]);
    a.g.seated.insert(a_me, (VAN, -1));
    both(&mut a, &mut b, "her van is known", 15, &|a, _| a.m.cars.net_of(VAN).is_some());
    rest(&mut a, &mut b, 2_500);
    assert_eq!(stored(&a, 21), ([BILLS - 2_000, GEMS], BANK - TRAILER_RENT), "nothing to the group for what was stolen");
    let s: Sight = asks(&a, 22, haul::GET, &()).unwrap();
    assert_eq!(s.store.unwrap().ride.map(|r| r.room), Some(room));
    let second = [(Loot::Gem, GEMS), (Loot::Bills, 100)];
    asks::<Sight>(&a, 23, haul::MAKE, &order(&second, By::Own)).unwrap();
    both(&mut a, &mut b, "loaded", 20, &|a, _| step(a) == Some(Step::Drive));
    let mine = bar(&a).unwrap().value;
    drive(&mut a, &mut b, false, door[1] + DROP_Y);
    both(&mut a, &mut b, "delivered", 15, &|a, _| bar(a).is_none());
    drive(&mut a, &mut b, false, door[1] + DROP_Y + 30.0);
    let home = [door[0], door[1] + 6.0, door[2]];
    a.g.seated.remove(&a_me);
    a.g.coords.insert(a_me, home);
    rest(&mut a, &mut b, 2_500);
    let bank = BANK - TRAILER_RENT + mine;
    assert_eq!(stored(&a, 24), ([BILLS - 2_100, 0], bank), "her group is paid");
    assert_eq!((purse(&a, 25), purse(&b, 25)), (a_had, b_had + worth));
    println!("delivered: {mine} to the group");

    // One that is on its way when the server stops.
    asks::<Sight>(&a, 30, haul::MAKE, &order(&[(Loot::Bills, 900)], By::Truck)).unwrap();
    a.g.hitched.clear();
    boards(&mut a, &mut b);
    assert_eq!(carried(&a, 31), (0, vec![900]));
    let y = a.g.coords[&a_me][1];
    drive(&mut a, &mut b, false, y + 300.0);
    restart("stop");
    for p in [&a, &b] {
        p.tx.send(Outgoing::Bye).unwrap();
    }
    drop((a, b));
    std::thread::sleep(Duration::from_millis(500));
    let mut a = join("SEVENTH_TEST_ADMIN");
    let a_me = me(&a);
    a.g.coords.insert(a_me, home);
    let begin = Instant::now();
    a.until("at the door", &mut |_| begin.elapsed() > Duration::from_secs(3));
    assert_eq!(stored(&a, 40), ([900, 0], bank), "the loot and the rent are back");
    assert!(asks::<Sight>(&a, 41, haul::GET, &()).unwrap().on.is_none());
    assert_eq!(purse(&a, 42), a_had);
    a.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(200));
}
