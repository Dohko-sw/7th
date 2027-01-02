//! The buildings where anyone buys a flat, and the garage one drives in.

use super::*;
use crate::crowd::{Kind, Near};
use crate::homes::bay::ACCELERATE;
use crate::natives::{Entity, Game};
use seventh_house::block::{self, places, Block, BaySold};
use seventh_house::talk::{Fetched, Go, ParkIn, Pick, Resident, Site, Stand};

const GARAGE: [f32; 4] = [10.0, 0.0, 9.0, 0.5];
const EXIT: [f32; 4] = [20.0, 0.0, 9.0, 0.0];
const STREET_CAR: Entity = [77, 0];

fn building() -> Home {
    let kinds = vec![block::Kind { shell: 7, price: 10_000 }, block::Kind { shell: 8, price: 4_000 }];
    let sold = Block { kinds, bays: vec![BaySold { bay: 1, price: 3_000, ..Default::default() }] };
    let site = Site { garage: Some(GARAGE), exit: Some(EXIT), ..Site::default() };
    Home { id: 4, shell: talk::NO_SHELL, name: "Le Mirador".into(), block: Some(sold), site: Some(site), ..home(Owner::Free) }
}

fn flat(owner: Owner) -> Home {
    let who = (owner != Owner::Me).then(|| "Zoé".to_string());
    Home { id: 9, unit: 4, bay: 1, block: None, name: "Le Mirador".into(), who, key: owner == Owner::Friend, owner, shell: 7, ..building() }
}

fn stand(car: i64, spot: u8) -> Stand {
    let state = base64::encode(&seventh_proto::condition::Condition::default().encode());
    Stand { home: 9, spot, car, model: HEAVY, look: 7, state }
}

fn garage_of(n: i64) -> Push {
    Push::Inside { home: 9, shell: -n, rev: 1, as_: As::Owner }
}

/// What the two keys do.
fn offers() -> (Option<String>, bool, &'static str) {
    let d = desk();
    (d.offer.clone(), d.change, d.other)
}

impl Run {
    fn lives_there(owner: Owner) -> Run {
        let mut r = Run::new(false);
        r.g.loaded_models.insert(HEAVY);
        r.g.ground = Some(9.0);
        r.push(&Push::Homes(vec![building(), flat(owner)]));
        r
    }

    fn me(&self) -> Entity {
        self.g.player.unwrap()
    }

    fn at(&mut self, at: [f32; 3]) {
        let me = self.me();
        self.g.coords.insert(me, at);
        look_again(self);
    }

    /// At the wheel of a vehicle of the street, on the garage's point; the server lets it in.
    fn drives_in(&mut self) {
        let me = self.me();
        self.g.add_vehicle(STREET_CAR, HEAVY, [10.4, 0.6, 9.4]);
        self.g.seated.insert(me, (STREET_CAR, -1));
        self.h.rides = Some((STREET_CAR, Some(5)));
        self.at([10.4, 0.6, 10.0]);
        assert_eq!(desk().offer.as_deref(), Some("Entrer au garage"));
        self.act();
        let put = self.call(talk::GARAGE_IN);
        assert_eq!(serde_json::from_str::<ParkIn>(&put.body).unwrap(), ParkIn { home: 9, net: 5, spot: None });
        self.push(&garage_of(1));
        self.answer(&put, &Id { id: 3 });
        assert_eq!(self.h.left.take(), Some(STREET_CAR), "no longer theirs to share");
        assert!(self.h.standing().contains(&STREET_CAR));
    }

    fn plan_comes(&mut self, n: u8) {
        let data = block::plan_of(n).unwrap().write();
        for (k, piece) in data.chunks(talk::PIECE).enumerate() {
            let get = self.call(talk::SHELL_GET);
            let at = k * talk::PIECE;
            assert_eq!(serde_json::from_str::<Get>(&get.body).unwrap(), Get { id: -i64::from(n), at });
            self.answer(&get, &Piece { at, of: data.len(), data: base64::encode(piece), rev: 1 });
        }
    }

    /// Inside, with what stands there; `aboard`: in that one.
    fn inside(&mut self, cars: Vec<Stand>, aboard: Option<i64>, waiting: usize) {
        self.plan_comes(1);
        self.push(&Push::Bay { home: 9, cars, aboard, waiting });
        self.until("inside", |r| r.h.step == Step::In);
        self.until("light", |_| desk().dark.0 == 0.0);
    }

    fn of(&self, id: i64) -> Entity {
        self.h.bay.car(id).expect("it stands there")
    }
}

#[test]
fn one_drives_in_sits_in_the_dark_until_all_stand_there_and_drives_out_again() {
    let mut r = Run::lives_there(Owner::Me);
    let me = r.me();
    r.drives_in();
    r.frames(60);
    assert!(desk().dark.0 == 1.0 && desk().dark.1 > r.now);
    r.plan_comes(1);
    r.push(&Push::Bay { home: 9, cars: vec![stand(3, 1), stand(5, 0)], aboard: Some(3), waiting: 1 });
    r.frames(100);
    assert!(matches!(r.h.step, Step::Coming { .. }), "not with the vehicle around them");
    r.g.seated.remove(&me);
    r.h.rides = None;
    r.until("inside", |r| r.h.step == Step::In);
    assert!(!r.g.existing.contains(&STREET_CAR) && desk().dark.0 == 1.0);
    r.until("light", |_| desk().dark.0 == 0.0);
    // In the one they came with, on its place, and all unlocked.
    let (mine, other) = (r.of(3), r.of(5));
    assert_eq!(r.g.seated[&me], (mine, -1));
    for (car, spot) in [(mine, 1), (other, 0)] {
        let [x, y, turn] = places(1)[spot];
        let p = r.g.coords[&car];
        assert!((p[0] - VOID[0] - x as f32 / 100.0).abs() < 0.01 && (p[1] - VOID[1] - y as f32 / 100.0).abs() < 0.01 && p[2] > VOID[2], "{p:?} {turn}");
        assert!(r.g.door_lock(car) == Some(1) && r.h.standing().contains(&car));
    }
    assert_eq!(desk().busy.as_deref(), Some("Accélère pour sortir du garage"));
    assert!(desk().offer.is_none());
    r.frames(200);
    assert!(r.g.frozen.contains(&mine), "nothing rolls in there");
    // They get out of it, and are not put back in.
    r.g.seated.remove(&me);
    let plan = block::plan_of(1).unwrap();
    let (floor, _) = scene::entry(&plan, VOID);
    r.push(&Push::Bay { home: 9, cars: vec![stand(3, 1), stand(5, 0)], aboard: Some(3), waiting: 1 });
    r.g.coords.insert(me, [floor[0], floor[1], floor[2] + BODY_M]);
    r.frames(30);
    assert!(!r.g.seated.contains_key(&me) && desk().busy.is_none());
    assert_eq!(offers(), (Some("Sortir".into()), true, "Monter à l'appart"));

    // At the wheel of the other.
    r.g.seated.insert(me, (other, 0));
    r.g.buttons.push(ACCELERATE);
    r.frames(3);
    assert!(r.out.is_empty() && desk().busy.is_none(), "beside the wheel it does nothing");
    r.g.seated.insert(me, (other, -1));
    r.frames(2);
    r.g.buttons.clear();
    assert!(r.out.is_empty() && r.g.log.iter().any(|l| l == "leave 16"), "out of the copy first");
    r.g.seated.remove(&me);
    r.frames(40);
    let out = r.call(talk::GARAGE_OUT);
    assert_eq!(serde_json::from_str::<Pick>(&out.body).unwrap(), Pick { home: 9, car: 5 });
    assert_eq!(desk().dark.0, 1.0);
    let s = stand(5, 0);
    r.answer(&out, &Fetched { car: 5, model: s.model, look: s.look, state: s.state });
    r.push(&Push::Outside { at: EXIT });
    assert!(!r.h.takes(EXIT, r.now));
    r.h.go_out(&mut r.g, Some(me));
    assert!(desk().dark.0 == 1.0, "dark on the way");
    // Somebody stands there: a little further along, after a moment.
    r.g.street = vec![Near { handle: [5, 0], id: 5, kind: Kind::Vehicle, pos: [20.5, 0.0, 9.5], ..crate::street::tests::a_car() }];
    r.at([20.0, 0.0, 10.0]);
    r.frames(100);
    assert!(!r.g.seated.contains_key(&me) && !r.g.existing.contains(&mine) && !r.g.existing.contains(&other));
    r.until("at the wheel", |r| r.g.seated.contains_key(&me));
    let (new, seat) = r.g.seated[&me];
    assert!(seat == -1 && r.g.coords[&new][..2] == [20.0, 6.5], "{:?}", r.g.coords[&new]);
    r.frames(60);
    assert!(desk().dark.0 == 0.0 && desk().busy.is_none() && !r.h.standing().contains(&new));
    r.h.rides = Some((new, Some(9)));
    r.frames(2);
    assert_eq!(serde_json::from_str::<talk::Drives>(&r.call(talk::GARAGE_IS).body).unwrap(), talk::Drives { car: 5, net: 9 });
}

#[test]
fn a_garage_that_lets_nothing_out_gives_the_picture_back() {
    let mut r = Run::lives_there(Owner::Me);
    let me = r.me();
    r.push(&garage_of(1));
    r.inside(vec![stand(3, 0)], None, 0);
    assert!(!r.g.seated.contains_key(&me), "come on foot");
    let car = r.of(3);
    let accelerates = |r: &mut Run| {
        r.g.seated.insert(me, (car, -1));
        r.g.buttons.push(ACCELERATE);
        r.frames(2);
        r.g.buttons.clear();
        r.g.seated.remove(&me);
        r.frames(30);
        r.call(talk::GARAGE_OUT)
    };
    let out = accelerates(&mut r);
    r.says(out.number, false, "la sortie de ce garage n'existe plus".into());
    r.frames(40);
    assert!(desk().dark.0 == 0.0 && r.g.existing.contains(&car) && r.h.step == Step::In);
    // The server let it out, and the player never gets there.
    let out = accelerates(&mut r);
    let s = stand(3, 0);
    r.answer(&out, &Fetched { car: 3, model: s.model, look: s.look, state: s.state });
    r.frames(2_600);
    assert!(desk().dark.0 == 0.0 && r.h.garage.idle());
    // The connection is lost half way.
    let out = accelerates(&mut r);
    assert!(desk().dark.0 == 1.0 && out.route == talk::GARAGE_OUT);
    r.h.leave(&mut r.g, Some(me));
    assert_eq!(desk().dark.0, 0.0);
    r.frames(3);
    assert!(!r.g.existing.contains(&car) && r.h.standing().is_empty());
}

#[test]
fn from_the_street_to_the_garage_up_to_the_rooms_and_back() {
    let mut r = Run::lives_there(Owner::Me);
    let me = r.me();
    r.at([10.0, 0.5, 10.0]);
    assert_eq!(desk().offer.as_deref(), Some("Entrer au garage"));
    assert_eq!(r.h.marks.len(), 2, "one point for the door, one for the garage");
    r.act();
    let go = r.call(talk::GARAGE_GO);
    assert_eq!(serde_json::from_str::<Go>(&go.body).unwrap(), Go { home: 9, garage: true });
    r.answer(&go, &());
    r.push(&garage_of(1));
    r.inside(vec![stand(3, 0)], None, 0);
    let car = r.of(3);
    r.frames(3);
    desk().changed = true;
    r.frame();
    let go = r.call(talk::GARAGE_GO);
    assert_eq!(serde_json::from_str::<Go>(&go.body).unwrap(), Go { home: 9, garage: false });
    r.answer(&go, &());
    r.push(&Push::Inside { home: 9, shell: 7, rev: 2, as_: As::Owner });
    assert!(r.h.away() && matches!(r.h.step, Step::Coming { .. }), "the streets are not seen in between");
    r.frames(2);
    assert!(!r.g.existing.contains(&car), "what stood there goes with it");
    let get = r.call(talk::SHELL_GET);
    let data = Plan::default().write();
    r.answer(&get, &Piece { at: 0, of: data.len(), data: base64::encode(&data), rev: 2 });
    assert!(r.g.frozen.contains(&me), "held while the floor changes");
    r.until("upstairs", |r| r.h.step == Step::In);
    r.frames(40);
    assert!(!r.g.frozen.contains(&me) && desk().dark.0 == 0.0);
    assert_eq!(offers(), (Some("Sortir".into()), true, "Descendre au garage"));
}

#[test]
fn a_friend_does_not_drive_what_stands_there_without_the_keys() {
    let mut r = Run::lives_there(Owner::Other);
    let me = r.me();
    r.push(&Push::Inside { home: 9, shell: -1, rev: 1, as_: As::Guest });
    r.inside(vec![stand(3, 0)], None, 0);
    let car = r.of(3);
    assert_eq!(r.g.door_lock(car), Some(2));
    r.g.seated.insert(me, (car, -1));
    r.g.buttons.push(ACCELERATE);
    r.frames(5);
    assert!(r.out.is_empty() && desk().busy.is_none());
    // It is taken out by whoever lives there.
    r.g.seated.remove(&me);
    r.push(&Push::Bay { home: 9, cars: vec![], aboard: None, waiting: 0 });
    r.frames(3);
    assert!(r.h.standing().is_empty() && !r.g.existing.contains(&car));
}

#[test]
fn the_door_of_a_building_has_a_card_of_its_own() {
    let mut r = Run::new(false);
    r.push(&Push::Homes(vec![building()]));
    r.frames(2);
    assert_eq!(desk().offer.as_deref(), Some("Le Mirador, à vendre"));
    r.act();
    assert_eq!(desk().mode(), Mode::Block);
    let said = r.told();
    assert!(said.contains("\"from\":4000") && said.contains("\"garages\":true") && said.contains("\"there\":null") && said.contains("\"mine\":null"), "{said}");
    let there = r.call(talk::THERE);
    r.answer(&there, &vec![Resident { home: 12, who: "Lou".into() }]);
    assert!(r.told().contains("Lou"));
    r.page(3, FromPage::HomeRing { id: 12 });
    let ring = r.call(talk::RING);
    assert_eq!(serde_json::from_str::<Id>(&ring.body).unwrap().id, 12);
    r.page(0, FromPage::BlockPhone { id: 4 });
    assert_eq!(desk().mode(), Mode::None);
    crate::phone::close();

    // Who lives there, and who has a double of someone's keys.
    for (owner, says) in [(Owner::Me, "\"mine\":9"), (Owner::Friend, "\"who\":\"Zoé\"")] {
        r.push(&Push::Homes(vec![building(), flat(owner)]));
        look_again(&mut r);
        r.act();
        let there = r.call(talk::THERE);
        r.says(there.number, false, "réessaie".into());
        let said = r.told();
        assert!(said.contains(says) && said.contains("\"there\":[]"), "{said}");
        if owner == Owner::Me {
            r.page(0, FromPage::HomeCard { id: 9 });
            assert!(desk().mode() == Mode::Card && r.told().contains("\"id\":9"));
        }
        r.page(0, FromPage::Close {});
    }
}

#[test]
fn a_building_is_drawn_and_sold_from_the_list() {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    r.push(&Push::Homes(vec![building(), flat(Owner::Me)]));
    super::manage::open_old(&mut r);
    let said = r.told();
    assert!(said.contains("\"kind\":\"block\"") && said.contains("\"id\":9,\"kind\":\"unit\",\"of\":4"), "{said}");
    let shells = r.call(talk::SHELLS);
    r.answer(&shells, &vec![ShellCard { id: 7, name: "Studio".into(), rev: 1, homes: 0 }]);
    r.page(1, FromPage::SiteNew { shell: None, house: false, block: true });
    let said = r.told();
    assert!(desk().mode() == Mode::Site && said.contains("\"block\":{\"kinds\":[]}") && said.contains("Garage de luxe"), "{said}");
    let block = building().block;
    let save = FromPage::HomeSave { id: 0, shell: 0, name: "Tour".into(), about: String::new(), price: 0, here: false, base: false, tier: None, rent: Some(0), sale: Some(true), block: block.clone() };
    r.page(2, save.clone());
    assert!(r.out.is_empty() && r.told().contains("entrée"));
    let point = |left| Point { at: (0.5, 0.5), off: false, left, right: false, middle: false };
    desk().hands.points = vec![point(false), point(true), point(false)];
    r.frames(2);
    r.page(3, save);
    let put: HomeEdit = serde_json::from_str(&r.call(talk::HOME_PUT).body).unwrap();
    assert_eq!((put.shell, put.base, put.block), (0, Some(false), block));
    // That of one that is there.
    r.h.works.as_mut().unwrap().over = true;
    r.frames(2);
    r.told();
    r.page(4, FromPage::SiteOpen { id: 4 });
    assert!(r.told().contains("\"price\":3000"));
}
