//! The loot of a storage and of a boot, on the screen.

use super::*;
use crate::condition::Change;
use seventh_house::loot::{Bag, Kit, Load, Loot, HOME_ROOM, KG};
use seventh_house::sack::{self, At, Empty, Lay, Lying, Move, Pile, Pour, Sack, Wear, Where, BOOT, GROUND_M};
use seventh_house::talk::StashPage;

const CAR: Entity = [77, 0];
const NET: u16 = 5;

fn pile(at: Where, bills: u32, take: Option<bool>) -> Pile {
    let room = if at == Where::Home(4) { HOME_ROOM } else { 100 * KG };
    Pile { at, load: Load([(Loot::Bills, bills)].into_iter().filter(|l| l.1 > 0).collect()), sacks: vec![], room, take }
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
fn the_bag_itself_goes_in_a_boot_and_back_on_ones_back() {
    let mut r = behind();
    r.act();
    let (get, at) = (r.call(sack::GET), Where::Car(NET));
    r.answer(&get, &pile(at, 2, Some(true)));
    r.frames(2);
    let v = seen(&r.told()).2;
    assert!(v["wears"].is_string() && v.get("sacks").is_none() && v["bag"]["load"][0]["photo"].is_string(), "{v}");
    r.page(8, FromPage::LootLay {});
    let call = r.call(sack::LAY);
    assert_eq!(serde_json::from_str::<Lay>(&call.body).unwrap(), Lay { at: Some(at) });
    r.net.kit = Arc::new(Kit::default());
    let sacks = vec![Sack { id: 31, bag: Bag::Sport, load: Load([(Loot::Bills, 9)].into()) }];
    r.answer(&call, &Pile { sacks, ..pile(at, 2, Some(true)) });
    r.frame();
    let told = r.told();
    let v = seen(&told).2;
    assert!(told.contains("\"n\":8") && v.get("wears").is_none(), "{told}");
    assert_eq!((v["sacks"][0]["id"].as_i64(), v["sacks"][0]["load"][0]["n"].as_i64(), v["sacks"][0]["name"].as_str()), (Some(31), Some(9), Some("Sac de sport")));
    r.page(9, FromPage::LootEmpty { id: 31 });
    let call = r.call(sack::EMPTY);
    assert_eq!(serde_json::from_str::<Empty>(&call.body).unwrap(), Empty { sack: 31, at });
    r.says(call.number, false, "quelqu'un a déjà pris ce sac".into());
    assert!(r.told().contains("déjà pris"));
    r.page(10, FromPage::LootWear { id: 31 });
    assert_eq!(serde_json::from_str::<Wear>(&r.call(sack::WEAR).body).unwrap(), Wear { sack: 31, at: Some(at) });
}

#[test]
fn a_bag_on_the_ground_is_seen_and_put_back_on() {
    let mut r = Run::new(false);
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [50.0, 50.0, 10.0]);
    r.g.ground = Some(9.0);
    r.net.kit = kit(9);
    crate::homes::lay_bag();
    r.frame();
    let call = r.call(sack::LAY);
    assert_eq!(call.body, "{}", "before the player");
    r.net.kit = Arc::new(Kit::default());
    let lying = |id, x, own, may| Lying { id, bag: Bag::Sport, at: [x, 50.0, 10.0, 1.0], who: "Beto".into(), own, may };
    r.push(&Push::Lying(vec![lying(3, 50.7, true, true), lying(4, 50.2, false, false), lying(5, 70.0, false, true)]));
    r.answer(&call, &());
    for _ in 0..40 {
        later(&mut r);
    }
    assert_eq!(r.h.bags.there(&r.g), 3);
    assert_eq!(offer().as_deref(), Some("Reprendre ton sac"), "the nearer one is a stranger's");
    r.act();
    let call = r.call(sack::WEAR);
    assert_eq!(serde_json::from_str::<Wear>(&call.body).unwrap(), Wear { sack: 3, at: None });
    r.net.kit = kit(9);
    r.push(&Push::Lying(vec![lying(5, 70.0, false, true)]));
    r.answer(&call, &());
    r.g.coords.insert(me, [70.0, 50.0 + GROUND_M * 0.5, 10.0]);
    later(&mut r);
    assert_eq!((r.h.bags.there(&r.g), offer()), (1, None), "one bag on a back");
    r.net.kit = Arc::new(Kit::default());
    later(&mut r);
    assert_eq!(offer().as_deref(), Some("Prendre le sac de Beto"));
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
