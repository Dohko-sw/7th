//! The loot of a storage and of a boot, on the screen.

use super::*;
use crate::condition::Change;
use seventh_house::loot::{Bag, Kit, Load, Loot, HOME_ROOM, KG};
use seventh_house::sack::{self, At, Move, Pile, Pour, Where, BOOT};
use seventh_house::talk::StashPage;

const CAR: Entity = [77, 0];
const NET: u16 = 5;

fn pile(at: Where, bills: u32, take: Option<bool>) -> Pile {
    let room = if at == Where::Home(4) { HOME_ROOM } else { 100 * KG };
    Pile { at, load: Load([(Loot::Bills, bills)].into_iter().filter(|l| l.1 > 0).collect()), room, take }
}

/// What the page was told last of the loot: how much there is in the bag and there.
fn seen(told: &str) -> (i64, i64, Value) {
    let last = told.rfind("{\"push\":\"loot\"").unwrap_or_else(|| panic!("no loot in {told}"));
    let v = serde_json::Deserializer::from_str(&told[last..]).into_iter::<Value>().next().unwrap().unwrap();
    let n = |side: &str| v["loot"][side]["load"].as_array().unwrap().iter().map(|g| g["n"].as_i64().unwrap()).sum();
    (n("bag"), n("there"), v["loot"].clone())
}

fn kit(bills: u32) -> Arc<Kit> {
    Arc::new(Kit { bag: Some(Bag::Sport), load: Load([(Loot::Bills, bills)].into()), tools: vec![] })
}

/// Right behind a car that faces north and stands.
fn behind() -> Run {
    let mut r = Run::new(false);
    let car = crate::street::tests::a_car();
    let model = 0xABCD;
    r.g.street = vec![crate::crowd::Near { handle: CAR, model, pos: [50.0, 53.5, 10.0], ..car }];
    r.g.sizes.insert(model, ([-1.0, -2.5, -0.5], [1.0, 2.5, 1.0]));
    r.g.coords.insert(CAR, [50.0, 53.5, 10.0]);
    r.g.locks.insert(CAR, 1);
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [50.0, 50.0, 10.0]);
    r.net.kit = kit(9);
    r.nets = vec![(CAR, NET)];
    later(&mut r);
    r
}

fn later(r: &mut Run) {
    r.now += 300;
    r.frames(2);
}

fn offer() -> Option<String> {
    desk().offer.clone()
}

#[test]
fn the_storage_shows_its_loot_and_follows_it() {
    let mut r = Run::new(false);
    let site = talk::Site { chests: vec![[30.0, 5.0, 9.0]], ..Default::default() };
    r.push(&Push::Homes(vec![Home { site: Some(site), ..home(Owner::Me) }]));
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [30.0, 5.0, 10.0]);
    r.net.kit = kit(9);
    later(&mut r);
    assert_eq!(offer().as_deref(), Some("Ouvrir le stockage"));
    r.act();
    let (things, loot) = (r.call(talk::STASH), r.call(sack::GET));
    let at = Where::Home(4);
    assert_eq!(serde_json::from_str::<At>(&loot.body).unwrap(), At { at });
    r.answer(&loot, &pile(at, 3, Some(false)));
    assert_eq!(desk().mode(), Mode::None, "with the rest of it");
    r.answer(&things, &StashPage { home: 4, take: true, items: vec![], weapons: vec![], more: false });
    r.frames(2);
    assert_eq!(desk().mode(), Mode::Stash);
    let (bag, there, v) = seen(&r.told());
    assert_eq!((bag, there, &v["boot"], &v["take"], v["there"]["room"].as_i64()), (9, 3, &Value::from(false), &Value::from(false), Some(HOME_ROOM)));
    r.page(6, FromPage::LootMove { what: Loot::Bills, n: 2, take: false });
    let call = r.call(sack::MOVE);
    assert_eq!(serde_json::from_str::<Move>(&call.body).unwrap(), Move { at, what: Loot::Bills, n: 2, take: false });
    r.net.kit = kit(7);
    r.answer(&call, &pile(at, 5, Some(false)));
    r.frame();
    let told = r.told();
    assert!(told.contains("\"n\":6") && seen(&told).0 == 7 && seen(&told).1 == 5, "{told}");
    // Someone else lays some; what one may do stays as it was.
    r.push(&Push::Loot(pile(at, 50, None)));
    r.push(&Push::Loot(pile(Where::Home(8), 1, None)));
    r.frame();
    let (_, there, v) = seen(&r.told());
    assert_eq!((there, &v["take"]), (50, &Value::from(false)));
    r.page(7, FromPage::LootPour { take: true });
    let call = r.call(sack::POUR);
    assert_eq!(serde_json::from_str::<Pour>(&call.body).unwrap(), Pour { at, take: true });
    r.says(call.number, false, "ton sac est plein".into());
    assert!(r.told().contains("ton sac est plein"));
    r.page(0, FromPage::Close {});
    r.push(&Push::Loot(pile(at, 1, None)));
    r.frames(3);
    assert!(!r.told().contains("\"push\":\"loot\",\"loot\":{"), "closed");
}

#[test]
fn an_older_server_has_a_storage_without_loot() {
    let mut r = Run::new(false);
    let site = talk::Site { chests: vec![[30.0, 5.0, 9.0]], ..Default::default() };
    r.push(&Push::Homes(vec![Home { site: Some(site), ..home(Owner::Me) }]));
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [30.0, 5.0, 10.0]);
    later(&mut r);
    r.act();
    let (things, loot) = (r.call(talk::STASH), r.call(sack::GET));
    r.says(loot.number, false, "route inconnue".into());
    r.answer(&things, &StashPage { home: 4, take: true, items: vec![], weapons: vec![], more: false });
    r.frames(2);
    assert_eq!(desk().mode(), Mode::Stash);
    assert!(r.told().contains("\"loot\":null"));
}

#[test]
fn a_boot_opens_from_behind_and_shuts_when_one_leaves() {
    let mut r = behind();
    assert_eq!(offer().as_deref(), Some("Ouvrir le coffre"));
    r.act();
    let get = r.call(sack::GET);
    let at = Where::Car(NET);
    assert_eq!(serde_json::from_str::<At>(&get.body).unwrap(), At { at });
    assert_eq!(offer(), None);
    r.answer(&get, &pile(at, 0, Some(true)));
    r.frames(2);
    assert_eq!(desk().mode(), Mode::Stash);
    let (bag, there, v) = seen(&r.told());
    assert!(bag == 9 && there == 0 && v["boot"] == Value::from(true) && v["name"].as_str().unwrap().starts_with("Coffre · "), "{v}");
    assert_eq!(r.g.changed, [Change::Door { door: BOOT, open: true }]);
    later(&mut r);
    assert_eq!(desk().mode(), Mode::Stash, "it stays as long as one stands there");
    r.push(&Push::Loot(pile(at, 4, None)));
    r.frame();
    assert_eq!(seen(&r.told()).1, 4);
    // It drives off.
    r.g.coords.insert(CAR, [50.0, 80.0, 10.0]);
    later(&mut r);
    assert_eq!(desk().mode(), Mode::None);
    assert_eq!(r.g.changed.last(), Some(&Change::Door { door: BOOT, open: false }));
}

#[test]
fn a_boot_is_offered_only_from_behind_a_vehicle_that_stands_and_is_not_locked() {
    let mut r = behind();
    let me = r.g.player.unwrap();
    let at = |r: &mut Run, x: f32, y: f32| {
        r.g.coords.insert(me, [x, y, 10.0]);
        later(r);
        offer().is_some()
    };
    assert!(at(&mut r, 50.5, 50.2) && !at(&mut r, 52.0, 53.5) && !at(&mut r, 50.0, 57.0) && !at(&mut r, 50.0, 47.0));
    r.g.velocities.insert(CAR, [0.0, 3.0, 0.0]);
    assert!(!at(&mut r, 50.0, 50.0));
    r.g.velocities.clear();
    r.g.locks.insert(CAR, 2);
    assert!(!at(&mut r, 50.0, 50.0), "its lock is picked first");
    // The one they drove last opens whatever its doors say.
    r.g.models.insert(CAR, 0xABCD);
    r.g.seated.insert(me, (CAR, -1));
    later(&mut r);
    assert_eq!(offer(), None, "not from its wheel");
    r.g.seated.clear();
    assert!(at(&mut r, 50.0, 50.0));
    r.nets.clear();
    assert!(!at(&mut r, 50.0, 50.0), "the server does not know it");
}
