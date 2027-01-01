use super::stash::{Player, raw};
use super::*;
use crate::homes::page::{Desk, desk};
use seventh_house::base64;
use seventh_house::dealer::{self, Buy, Showroom};
use seventh_house::page::FromPage;
use seventh_house::plan::Plan;
use seventh_house::talk::{self, HomeEdit, Id, Put, Site, What};
use seventh_house::vehicles;
use seventh_proto::phone::Call;
use seventh_proto::roster::Ask;
use std::time::{Duration, Instant};

/// Around the door, where the world begins for a new character.
const GARAGE: [f32; 2] = [15.0, 0.0];
const PLACE: [f32; 2] = [30.0, 10.0];

fn phone(p: &Player, number: u32, route: &str, body: &impl serde::Serialize) -> Result<Showroom, String> {
    asks(p, number, route, body)
}

/// What the phone is answered.
pub(super) fn asks<T: serde::de::DeserializeOwned>(p: &Player, number: u32, route: &str, body: &impl serde::Serialize) -> Result<T, String> {
    p.tx.send(Outgoing::Call(Call { number, route: route.into(), body: serde_json::to_string(body).unwrap() })).unwrap();
    let begin = Instant::now();
    loop {
        if let Some(s) = p.shared.lock().unwrap().phone.iter().find(|s| s.number == number) {
            return if s.ok { Ok(serde_json::from_str(&s.body).unwrap()) } else { Err(s.body.clone()) };
        }
        assert!(begin.elapsed() < Duration::from_secs(10), "{route} is not answered");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A vehicle bought on the phone, taken out of the garage, left on a parking place, still there for
/// the next game and driven away again: as [`super::stash`], on a new database.
#[test]
#[ignore]
fn a_vehicle_over_a_server() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let admin = env("SEVENTH_TEST_ADMIN");
    let (ticket, id) = admin.trim().split_once(' ').unwrap();
    let cfg = Config { server: env("SEVENTH_TEST_SERVER"), token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() };
    let id: i64 = id.parse().unwrap();
    let bike = vehicles::sold().iter().flat_map(|c| &c.cars).min_by_key(|c| c.price).unwrap();
    let model = vehicles::find(bike.id).unwrap().id;
    let join = || {
        *desk() = Desk::new();
        let (shared, tx) = crate::net::start(&cfg).unwrap();
        let mut g = world(&[]);
        g.bag = Some(Default::default());
        g.ground = Some(9.0);
        let mut p = Player { g, m: Machine::new(&cfg), shared, tx, told: String::new() };
        p.g.loaded_models.extend([seventh_proto::wardrobe::JASON, seventh_proto::wardrobe::LUCIA, model]);
        p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
        p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
        p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id } }).unwrap();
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

    let mut p = join();
    p.until("an administrator", &mut |_| crate::homes::is_admin());
    let door = p.g.coords[&me(&p)];
    let at = |by: [f32; 2], turn: f32| [door[0] + by[0], door[1] + by[1], 9.0, turn];
    let data = Plan::default().write();
    let put = Put { what: What::Shell { id: 0, name: "Studio".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    raw(&p.shared, &p.tx, 900_001, talk::PUT, &put).unwrap();
    let site = Site { garage: Some(at(GARAGE, 0.0)), exit: Some(at([15.0, 12.0], 1.0)), spots: vec![at(PLACE, 0.5)], ..Site::default() };
    let home = HomeEdit { id: 0, shell: 1, door: at([0.0, 0.0], 0.0), name: "Le Phare".into(), about: String::new(), price: 500, base: Some(false), tier: None, site: Some(site), rent: None, sale: None, block: None };
    raw(&p.shared, &p.tx, 900_002, talk::HOME_PUT, &home).unwrap();

    // No garage, no vehicle; then the home, and the vehicle into its garage.
    let room = phone(&p, 1, dealer::HOME, &()).unwrap();
    assert!(room.garages.is_empty() && room.sale.len() == 1 && room.cars.is_empty(), "{room:?}");
    let buy = Buy { id: model, price: bike.price, home: 1, card: true };
    assert!(phone(&p, 2, dealer::BUY, &buy).is_err());
    p.page(3, FromPage::HomeBuy { id: 1, card: true }).unwrap();
    let room = phone(&p, 4, dealer::BUY, &buy).unwrap();
    assert!(room.cars.len() == 1 && !room.cars[0].spot && room.cars[0].home_id == Some(1) && room.garages[0].has == 1, "{room:?}");

    let walk = |p: &mut Player, to: [f32; 2]| {
        let who = me(p);
        p.g.coords.insert(who, [door[0] + to[0], door[1] + to[1], 10.0]);
    };
    walk(&mut p, GARAGE);
    press(&mut p, "Sortir un véhicule");
    p.until("at the wheel", &mut |p| p.g.seated.contains_key(&me(p)));
    let car = p.g.seated[&me(&p)].0;
    p.until("shared", &mut |p| p.m.cars.net_of(car).is_some());
    let begin = Instant::now();
    p.until("known as theirs", &mut |_| begin.elapsed() > Duration::from_secs(3));
    assert!(phone(&p, 5, dealer::HOME, &()).unwrap().cars[0].out);

    // Onto the place, and out of it.
    walk(&mut p, PLACE);
    p.g.coords.insert(car, [door[0] + PLACE[0], door[1] + PLACE[1], 9.5]);
    press(&mut p, "Garer ce véhicule ici");
    p.until("held on its place", &mut |p| p.g.frozen.contains(&car));
    let begin = Instant::now();
    p.until("getting out", &mut |p| !p.g.seated.contains_key(&me(p)) || begin.elapsed() > Duration::from_secs(1));
    let who = me(&p);
    p.g.seated.remove(&who);
    p.until("it stands there", &mut |p| p.m.homes.standing().contains(&car) && p.m.cars.net_of(car).is_none());
    let begin = Instant::now();
    p.until("and stays", &mut |_| begin.elapsed() > Duration::from_secs(5));
    assert!(p.g.existing.contains(&car) && p.g.frozen.contains(&car) && p.g.locks.get(&car) == Some(&2));
    let room = phone(&p, 6, dealer::HOME, &()).unwrap();
    assert!(room.cars.len() == 1 && room.cars[0].spot && !room.cars[0].out && room.garages[0].has == 0, "{room:?}");
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(400));

    // The next game makes its own.
    let mut p = join();
    walk(&mut p, [PLACE[0], PLACE[1] + 2.5]);
    p.until("there again", &mut |p| p.m.homes.standing().iter().any(|c| p.g.frozen.contains(c)));
    let stands = *p.m.homes.standing().iter().next().unwrap();
    press(&mut p, "Prendre");
    p.until("at its wheel", &mut |p| p.g.seated.get(&me(p)).is_some_and(|s| s.0 == stands));
    p.until("theirs to share", &mut |p| p.m.cars.net_of(stands).is_some());
    let begin = Instant::now();
    p.until("known as out", &mut |_| begin.elapsed() > Duration::from_secs(3));
    assert!(p.g.existing.contains(&stands) && p.m.homes.standing().is_empty());
    let room = phone(&p, 7, dealer::HOME, &()).unwrap();
    assert!(room.cars.len() == 1 && room.cars[0].out, "{room:?}");
    // Refused while it is out; and a home with its vehicle is not taken away.
    assert!(phone(&p, 8, dealer::DROP, &Id { id: room.cars[0].id }).unwrap_err().contains("dehors"));
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(200));
}
