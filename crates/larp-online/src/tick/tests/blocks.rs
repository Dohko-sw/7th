use super::stash::{Player, raw};
use super::wheels::asks;
use super::*;
use crate::homes::page::{Desk, desk};
use seventh_house::base64;
use seventh_house::block::{Block, BaySold, Kind};
use seventh_house::dealer::{self, Buy, Showroom};
use seventh_house::estate::{self, Estate, Take};
use seventh_house::plan::Plan;
use seventh_house::talk::{self, HomeEdit, Id, Put, Site, VOID, What};
use seventh_house::vehicles;
use seventh_proto::roster::Ask;
use std::time::{Duration, Instant};

const GARAGE: [f32; 2] = [15.0, 0.0];
const EXIT: [f32; 2] = [15.0, 12.0];

/// Two players buy the same flat of a building; each has their own. One drives their vehicle into
/// its garage, gets out there, goes up, and drives it out again. As [`super::stash`], on a new
/// database.
#[test]
#[ignore]
fn a_building_over_a_server() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let bike = vehicles::sold().iter().flat_map(|c| &c.cars).min_by_key(|c| c.price).unwrap();
    let model = vehicles::find(bike.id).unwrap().id;
    let join = |who: &str| {
        let who = env(who);
        let (ticket, id) = who.trim().split_once(' ').unwrap();
        let cfg = Config { server: env("SEVENTH_TEST_SERVER"), token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() };
        *desk() = Desk::new();
        let (shared, tx) = crate::net::start(&cfg).unwrap();
        let mut g = world(&[]);
        g.bag = Some(Default::default());
        g.ground = Some(9.0);
        let mut p = Player { g, m: Machine::new(&cfg), shared, tx, told: String::new() };
        p.g.loaded_models.extend([seventh_proto::wardrobe::MAN, seventh_proto::wardrobe::WOMAN, model]);
        p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
        p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
        p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: id.parse().unwrap() } }).unwrap();
        desk().ready = true;
        p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
        p
    };
    let press = |p: &mut Player, offer: &str| {
        p.until(offer, &mut |_| desk().offer.as_deref().is_some_and(|o| o.contains(offer)));
        for held in [false, true, false] {
            let _ = desk().act(held, b'E', true);
        }
    };
    let me = |p: &Player| p.g.player.unwrap();
    let inside = |p: &Player| p.g.coords[&me(p)][0] > VOID[0] - 500.0;
    let light = |p: &mut Player| p.until("light", &mut |_| desk().dark.0 == 0.0);

    let mut p = join("SEVENTH_TEST_ADMIN");
    p.until("an administrator", &mut |_| crate::homes::is_admin());
    let door = p.g.coords[&me(&p)];
    let at = |by: [f32; 2], turn: f32| [door[0] + by[0], door[1] + by[1], 9.0, turn];
    let data = Plan::default().write();
    let put = Put { what: What::Shell { id: 0, name: "Studio".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    raw(&p.shared, &p.tx, 900_001, talk::PUT, &put).unwrap();
    let site = Site { garage: Some(at(GARAGE, 0.0)), exit: Some(at(EXIT, 1.0)), ..Site::default() };
    let sold = Block { kinds: vec![Kind { shell: 1, price: 400 }], bays: vec![BaySold { bay: 1, price: 100, ..Default::default() }] };
    let home = HomeEdit { id: 0, shell: 0, door: at([0.0, 0.0], 0.0), name: "Le Mirador".into(), about: String::new(), price: 0, base: Some(false), tier: None, site: Some(site), rent: None, sale: None, block: Some(sold) };
    raw(&p.shared, &p.tx, 900_002, talk::HOME_PUT, &home).unwrap();

    // Bought on the phone, with its garage, then a vehicle for it.
    let sale: Estate = asks(&p, 1, estate::HOME, &()).unwrap();
    assert!(sale.blocks.len() == 1 && sale.mine.is_empty() && sale.ads.is_empty(), "{sale:?}");
    let take = Take { id: 1, shell: 1, bay: 1, price: 500, card: true };
    assert!(asks::<Estate>(&p, 2, estate::TAKE, &Take { price: 400, ..take }).is_err(), "not the price that was shown");
    let mine: Estate = asks(&p, 3, estate::TAKE, &take).unwrap();
    let flat = mine.mine[0].is.id;
    assert!(mine.mine[0].block == Some(1) && mine.mine[0].bay.is_some() && flat != 1, "{mine:?}");
    assert!(asks::<Estate>(&p, 4, estate::TAKE, &take).is_err(), "one each");
    let room: Showroom = asks(&p, 5, dealer::BUY, &Buy { id: model, price: bike.price, home: flat, card: true }).unwrap();
    assert!(room.cars.len() == 1 && room.cars[0].home_id == Some(flat), "{room:?}");

    // On foot into the garage: it stands there, and is driven out.
    let walk = |p: &mut Player, to: [f32; 2]| {
        let who = me(p);
        p.g.coords.insert(who, [door[0] + to[0], door[1] + to[1], 10.0]);
    };
    walk(&mut p, GARAGE);
    press(&mut p, "Entrer au garage");
    p.until("in the garage", &mut |p| inside(p) && !p.m.homes.standing().is_empty());
    light(&mut p);
    let stands = *p.m.homes.standing().iter().next().unwrap();
    let who = me(&p);
    p.g.seated.insert(who, (stands, -1));
    let accelerate = crate::clothes::joaat("input_", "veh_accelerate");
    p.g.buttons.push(accelerate);
    p.until("dark", &mut |_| desk().dark.0 == 1.0);
    p.g.buttons.clear();
    p.g.seated.remove(&who);
    p.until("outside, at the wheel", &mut |p| p.g.seated.get(&me(p)).is_some_and(|s| s.0 != stands));
    light(&mut p);
    let car = p.g.seated[&me(&p)].0;
    let out = p.g.coords[&car];
    assert!((out[0] - door[0] - EXIT[0]).hypot(out[1] - door[1] - EXIT[1]) < 15.0 && !p.g.existing.contains(&stands), "{out:?}");
    p.until("shared", &mut |p| p.m.cars.net_of(car).is_some());
    let begin = Instant::now();
    p.until("known as theirs", &mut |_| begin.elapsed() > Duration::from_secs(3));
    assert!(asks::<Showroom>(&p, 6, dealer::HOME, &()).unwrap().cars[0].out);

    // Driven in: the player is inside with it, and sits in it.
    p.g.coords.insert(car, [door[0] + GARAGE[0], door[1] + GARAGE[1], 9.5]);
    walk(&mut p, GARAGE);
    press(&mut p, "Entrer au garage");
    let begin = Instant::now();
    p.until("getting out of the one in the street", &mut |p| p.g.log.iter().any(|l| l == "leave 16") && begin.elapsed() > Duration::from_secs(1));
    p.g.seated.remove(&who);
    p.until("inside, in it", &mut |p| inside(p) && p.g.seated.get(&me(p)).is_some_and(|s| s.0 != car && s.1 == -1));
    light(&mut p);
    let held = p.g.seated[&me(&p)].0;
    assert!(!p.g.existing.contains(&car) && p.m.cars.net_of(held).is_none(), "nobody else is told of it");
    p.g.seated.remove(&who);
    let room: Showroom = asks(&p, 7, dealer::HOME, &()).unwrap();
    assert!(!room.cars[0].out && room.cars[0].home_id == Some(flat), "{room:?}");

    // Up to the rooms.
    p.until("the two ways", &mut |_| desk().change && desk().offer.as_deref() == Some("Sortir"));
    desk().changed = true;
    p.until("upstairs", &mut |p| !p.g.existing.contains(&held) && desk().change && desk().other == "Descendre au garage");
    light(&mut p);
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(400));

    // Someone else buys the same one, and finds it empty.
    let mut q = join("SEVENTH_TEST_OTHER");
    let sale: Estate = asks(&q, 11, estate::HOME, &()).unwrap();
    assert!(sale.blocks.len() == 1 && sale.mine.is_empty(), "{sale:?}");
    let theirs: Estate = asks(&q, 12, estate::TAKE, &take).unwrap();
    assert!(theirs.mine.len() == 1 && theirs.mine[0].is.id != flat);
    let there = raw(&q.shared, &q.tx, 900_003, talk::THERE, &Id { id: 1 }).unwrap();
    assert!(there.as_array().is_some_and(|a| a.iter().all(|r| r["home"] != theirs.mine[0].is.id)), "{there}");
    walk(&mut q, GARAGE);
    press(&mut q, "Entrer au garage");
    q.until("in their own", &mut |p| inside(p) && desk().offer.as_deref() == Some("Sortir"));
    assert!(q.m.homes.standing().is_empty());
    q.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(200));
}
