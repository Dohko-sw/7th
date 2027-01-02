use super::*;
use crate::chest::{self, Next, Wants};
use seventh_house::food::{self, Done, Fridge, Lot, DISH};
use seventh_house::made;
use seventh_house::plan::Item;
use seventh_house::talk::HasNow;
use seventh_proto::things::{Stack, Things};

const APPLE: u32 = 0xF768_0B7A;
const MILK: u32 = 1;

fn ours(model: &str, at: [i32; 2], turn: i32) -> Item {
    let key = seventh_house::catalogue::all().iter().find(|o| o.model == model).unwrap().key;
    Item { model: key, at: [at[0], at[1], 0], turn }
}

/// Before a fridge that stands against the north wall, an oven three metres to its left.
fn inside() -> Run {
    let mut r = Run::new(false);
    r.push(&Push::Homes(vec![home(Owner::Me)]));
    r.push(&Push::Inside { home: 4, shell: 7, rev: 2, as_: As::Owner });
    let get = r.call(talk::SHELL_GET);
    let plan = Plan { items: vec![ours("7th_kitchen_hob_pale", [-300, 200], 0), ours("7th_kitchen_fridge", [0, 200], 0)], ..Plan::default() };
    let data = plan.write();
    r.answer(&get, &Piece { at: 0, of: data.len(), data: base64::encode(&data), rev: 2 });
    r.until("inside", |r| r.h.step == Step::In);
    stand(&mut r, [0.0, 1.25]);
    r
}

fn stand(r: &mut Run, at: [f32; 2]) {
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [VOID[0] + at[0], VOID[1] + at[1], VOID[2] + BODY_M]);
    r.g.headings.insert(me, 0.0);
    r.frames(40);
}

fn has(foods: &[(u32, u32)]) -> Fridge {
    Fridge { home: 4, fills: true, takes: true, foods: foods.iter().map(|&(item, n)| Lot { item, n }).collect() }
}

/// Its food and the player's, as the page was told last.
fn seen(told: &str) -> (i64, i64) {
    let last = told.rfind("{\"push\":\"fridge\"").unwrap_or_else(|| panic!("no fridge in {told}"));
    let v = serde_json::Deserializer::from_str(&told[last..]).into_iter::<Value>().next().unwrap().unwrap();
    let n = |side: &str| v["fridge"][side].as_array().unwrap().iter().map(|g| g["n"].as_i64().unwrap()).sum();
    (n("foods"), n("me"))
}

fn open(r: &mut Run, foods: &[(u32, u32)]) {
    r.act();
    let get = r.call(food::GET);
    assert_eq!(desk().mode(), Mode::None, "not before there is something to show");
    r.answer(&get, &has(foods));
    assert_eq!(desk().mode(), Mode::Fridge);
}

#[test]
fn a_fridge_opens_on_what_is_in_it_and_its_door_goes_back() {
    let mut r = inside();
    assert_eq!(desk().offer.as_deref(), Some("Ouvrir le frigo"));
    open(&mut r, &[(APPLE, 3), (MILK, 1)]);
    assert_eq!(seen(&r.told()), (4, 0));
    assert_eq!(desk().offer, None);
    // Its own door is the one that turns: the walls are drawn without it meanwhile.
    let scene = |r: &Run| r.h.scene.as_ref().unwrap().ajar();
    r.until("the door stands", |r| scene(r) == Some((0, 1)));
    r.frames(200);
    let hinge = [VOID[0] + 0.35, VOID[1] + 2.0 - 0.286, VOID[2]];
    let door = |r: &Run| r.g.coords.iter().filter(|(e, at)| r.g.existing.contains(*e) && near(**at, hinge) < 0.01).count();
    assert!(door(&r) >= 1, "it turns about its hinge");
    // Someone else drinks the milk; another home's is not this one's.
    r.push(&Push::Fridge { home: 4, foods: vec![Lot { item: APPLE, n: 3 }] });
    r.push(&Push::Fridge { home: 5, foods: vec![] });
    r.frame();
    assert_eq!(seen(&r.told()), (3, 0));
    r.h.owns(Some(&Things { stacks: [(APPLE, Stack { slot: 7, n: 2 }), (0xD280_1C3F, Stack { slot: 7, n: 1 })].into(), ..Things::default() }));
    r.frame();
    assert_eq!(seen(&r.told()), (3, 2), "food alone");
    r.page(0, FromPage::Close {});
    assert_eq!(desk().mode(), Mode::None);
    r.until("the door is the wall's again", |r| scene(r).is_none());
    r.frames(300);
    assert_eq!(door(&r), 0);
    assert_eq!(desk().offer.as_deref(), Some("Ouvrir le frigo"));
}

#[test]
fn what_is_eaten_gives_health_once_the_server_said_so() {
    let mut r = inside();
    let me = r.g.player.unwrap();
    r.g.facts.health = Some(0.5);
    open(&mut r, &[(APPLE, 1)]);
    r.page(3, FromPage::FridgeEat { item: APPLE });
    let eat = r.call(food::EAT);
    assert_eq!((eat.body.as_str(), r.g.facts.health), (&*format!("{{\"item\":{APPLE},\"n\":1}}"), Some(0.5)));
    r.says(eat.number, false, "il n'y en a plus".into());
    r.frame();
    assert!(r.told().contains("il n'y en a plus") && r.g.facts.health == Some(0.5));
    r.page(4, FromPage::FridgeEat { item: APPLE });
    let eat = r.call(food::EAT);
    r.answer(&eat, &Done { stack: None, now: has(&[]) });
    r.frames(3);
    assert!((r.g.facts.health.unwrap() - 0.55).abs() < 0.001 && r.g.scenarios.contains_key(&me));
    assert_eq!(seen(&r.told()), (0, 0));
    // The screen stays, and the body is the player's again by itself.
    r.frames(700);
    assert!(desk().mode() == Mode::Fridge && !r.g.frozen.contains(&me) && !r.g.scenarios.contains_key(&me));
}

#[test]
fn the_bag_and_the_fridge_exchange_as_a_storage_does() {
    let mut r = inside();
    open(&mut r, &[(APPLE, 5)]);
    r.page(5, FromPage::FridgeTake { item: APPLE, n: 2 });
    r.page(6, FromPage::FridgePut { item: APPLE, n: 1 });
    assert!(r.told().contains("attends"), "one at a time");
    assert_eq!(chest::next(r.now, (1, 4)), Next::Wants(Wants::Take(APPLE, 2)));
    let (_, call) = chest::send((1, 4), false, None).unwrap();
    assert_eq!(call.route, food::TAKE);
    let stack = HasNow { item: APPLE, slot: 0, n: 2 };
    r.answer(&call, &Done { stack: Some(stack), now: has(&[(APPLE, 3)]) });
    r.frame();
    assert_eq!(seen(&r.told()).0, 3);
    assert!(matches!(chest::next(r.now, (1, 4)), Next::Done(c) if c.stack == Some(stack)));
}

#[test]
fn a_dish_cooks_for_a_while_and_is_given_up_with_the_screen() {
    let mut r = inside();
    stand(&mut r, [-3.0, 1.3]);
    assert_eq!(desk().offer.as_deref(), Some("Cuisiner"));
    open(&mut r, &[(APPLE, 1), (MILK, 1)]);
    assert!(r.told().contains("\"cooks\":true") && r.h.scene.as_ref().unwrap().ajar().is_none());
    let cook = || FromPage::FridgeCook { foods: vec![APPLE, MILK] };
    r.page(7, cook());
    r.page(8, cook());
    assert!(r.told().contains("ça cuit déjà"));
    assert!(!r.out.iter().any(|c| c.route == food::COOK));
    r.page(0, FromPage::Close {});
    r.now += food::COOK_MS;
    r.frames(400);
    assert!(!r.out.iter().any(|c| c.route == food::COOK), "nothing is lost when one goes");
    open(&mut r, &[(APPLE, 1), (MILK, 1)]);
    r.page(9, cook());
    r.now += food::COOK_MS;
    r.frames(2);
    let call = r.call(food::COOK);
    assert_eq!(call.body, format!("{{\"foods\":[{APPLE},{MILK}]}}"));
    r.answer(&call, &Done { stack: None, now: has(&[(DISH, 1)]) });
    r.frame();
    let told = r.told();
    assert!(seen(&told).0 == 1 && told.contains("Plat maison") && told.contains("\"n\":9"), "{told}");
}

#[test]
fn a_server_of_before_says_so_and_nothing_stays_open() {
    let mut r = inside();
    r.act();
    let get = r.call(food::GET);
    r.says(get.number, false, "route inconnue".into());
    r.frames(3);
    assert!(desk().mode() == Mode::None && !r.h.kitchen.is_open() && r.h.scene.as_ref().unwrap().ajar().is_none());
    assert_eq!(desk().offer.as_deref(), Some("Ouvrir le frigo"));
    assert!(made::is_ours(made::FRIDGE));
}
