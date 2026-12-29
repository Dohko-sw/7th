//! What stands on the parking places.

use super::*;
use crate::crowd::{Kind, Near};
use crate::natives::{Entity, Game};
use seventh_house::talk::{Fetched, ParkIn, Pick, Stand};

const PLACE: [f32; 4] = [10.0, 0.0, 9.0, 0.5];
const LOCKED: i32 = 2;

fn flat_with_places(owner: Owner) -> Home {
    let site = talk::Site { spots: vec![PLACE, [16.0, 0.0, 9.0, 0.5]], ..talk::Site::default() };
    Home { site: Some(site), ..home(owner) }
}

fn stand(car: i64, spot: u8) -> Stand {
    let state = base64::encode(&seventh_proto::condition::Condition::default().encode());
    Stand { home: 4, spot, car, model: HEAVY, look: 7, state }
}

impl Run {
    fn parking(owner: Owner) -> Run {
        let mut r = Run::new(false);
        r.g.loaded_models.insert(HEAVY);
        r.g.ground = Some(9.0);
        r.push(&Push::Homes(vec![flat_with_places(owner)]));
        r
    }

    fn stand_at(&mut self, at: [f32; 3]) {
        let me = self.g.player.unwrap();
        self.g.coords.insert(me, at);
        look_again(self);
    }

    fn standing(&self) -> Vec<Entity> {
        self.h.standing().into_iter().collect()
    }
}

#[test]
fn what_stands_there_is_made_locked_and_goes_with_the_distance() {
    let mut r = Run::parking(Owner::Other);
    r.stand_at([10.0, 200.0, 10.0]);
    r.push(&Push::Stands(vec![stand(3, 0), stand(5, 1)]));
    r.frames(300);
    assert!(r.standing().is_empty(), "too far to be seen");
    r.stand_at([10.0, 40.0, 10.0]);
    r.frames(700);
    let cars = r.standing();
    assert_eq!(cars.len(), 2);
    for car in &cars {
        assert!(r.g.whole.contains(car) && r.g.frozen.contains(car) && r.g.door_lock(*car) == Some(LOCKED), "{car:?}");
        assert!(r.g.hidden.iter().rev().find(|h| h.0 == *car) == Some(&(*car, false)));
    }
    assert!(r.g.log.iter().any(|l| l.starts_with("preset") && l.ends_with(" 7")));
    // Nothing to do for who has no keys.
    r.stand_at([10.0, 2.5, 10.0]);
    assert_eq!(desk().offer, None);
    // One is taken by its owner somewhere: only the other is left; and none far from here.
    r.push(&Push::Stands(vec![stand(5, 1)]));
    r.frames(30);
    assert_eq!(r.standing().len(), 1);
    r.stand_at([10.0, 300.0, 10.0]);
    r.frames(30);
    assert!(r.standing().is_empty() && cars.iter().all(|c| !r.g.existing.contains(c)));
}

#[test]
fn an_empty_one_of_the_street_leaves_its_place_and_a_players_is_waited_for() {
    let mut r = Run::parking(Owner::Other);
    let other = |mission| Near { handle: [5, 0], id: 5, kind: Kind::Vehicle, model: 1, pos: [10.5, 0.0, 9.5], heading: 0.0, mission, player: false, dead: false, train: false, ride: None };
    r.g.add_vehicle([5, 0], 1, [10.5, 0.0, 9.5]);
    r.g.street = vec![other(true)];
    r.push(&Push::Stands(vec![stand(3, 0)]));
    r.frames(200);
    assert!(r.standing().is_empty() && r.g.existing.contains(&[5, 0]));
    r.g.street = vec![other(false)];
    r.frames(30);
    assert!(!r.g.existing.contains(&[5, 0]));
    r.g.street.clear();
    r.frames(300);
    assert_eq!(r.standing().len(), 1);
}

#[test]
fn one_leaves_ones_vehicle_on_a_place_and_takes_the_same_one_again() {
    let mut r = Run::parking(Owner::Me);
    let me = r.g.player.unwrap();
    let car = [77, 0];
    r.g.add_vehicle(car, HEAVY, [10.4, 0.6, 9.4]);
    r.g.seated.insert(me, (car, -1));
    r.h.rides = Some((car, Some(5)));
    r.stand_at([10.4, 0.6, 10.0]);
    assert_eq!(desk().offer.as_deref(), Some("Garer ce véhicule ici"));
    assert_eq!(r.h.marks.iter().filter(|m| m.1 > 2.0).count(), 2, "both free places are shown to who drives");
    r.act();
    let put = r.call(talk::GARAGE_IN);
    assert_eq!(serde_json::from_str::<ParkIn>(&put.body).unwrap(), ParkIn { home: 4, net: 5, spot: Some(0) });
    r.answer(&put, &Id { id: 3 });
    assert_eq!(r.g.coords[&car][..2], [10.0, 0.0], "straight on its place");
    assert!(r.h.left.is_none(), "not with the player in it");
    r.g.seated.remove(&me);
    r.h.rides = None;
    r.frames(2);
    assert_eq!(r.h.left.take(), Some(car));
    assert!(r.standing() == [car] && r.g.existing.contains(&car) && r.g.door_lock(car) == Some(LOCKED));
    r.push(&Push::Stands(vec![stand(3, 0)]));
    r.frames(400);
    assert!(r.standing() == [car] && r.g.frozen.contains(&car), "the same one, not a second");
    // Beside it, on foot.
    r.stand_at([10.0, 2.0, 10.0]);
    assert_eq!(desk().offer.as_deref(), Some("Prendre : Emerus"));
    r.act();
    let out = r.call(talk::GARAGE_OUT);
    assert_eq!(serde_json::from_str::<Pick>(&out.body).unwrap(), Pick { home: 4, car: 3 });
    let s = stand(3, 0);
    r.answer(&out, &Fetched { car: 3, model: s.model, look: s.look, state: s.state });
    assert_eq!(r.g.seated[&me], (car, -1));
    assert!(r.standing().is_empty() && !r.g.frozen.contains(&car) && !r.g.whole.contains(&car) && r.g.door_lock(car) == Some(1));
    r.push(&Push::Stands(vec![]));
    r.h.rides = Some((car, Some(9)));
    r.frames(2);
    assert_eq!(serde_json::from_str::<talk::Drives>(&r.call(talk::GARAGE_IS).body).unwrap(), talk::Drives { car: 3, net: 9 });
    assert!(r.g.existing.contains(&car));
}

#[test]
fn one_the_server_did_not_keep_and_one_that_fell_are_put_right() {
    let mut r = Run::parking(Owner::Me);
    let g = &mut r.g;
    g.add_vehicle([77, 0], HEAVY, [10.0, 0.0, 9.4]);
    r.h.stands.adopt(g, r.now, 3, [77, 0], PLACE);
    r.stand_at([10.0, 30.0, 10.0]);
    r.frames(1_400);
    assert!(r.standing().is_empty() && !r.g.existing.contains(&[77, 0]), "nobody spoke of it");
    r.push(&Push::Stands(vec![stand(3, 0)]));
    r.frames(130);
    let car = r.standing()[0];
    r.g.coords.insert(car, [10.0, 0.0, -30.0]);
    r.frames(200);
    assert!(r.g.coords[&car][2] > 9.0 && r.g.frozen.contains(&car));
    // Out of the world: none is left behind.
    r.h.leave(&mut r.g, None);
    assert!(!r.g.existing.contains(&car) && r.standing().is_empty());
}
