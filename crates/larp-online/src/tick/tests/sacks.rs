use super::acts::me;
use super::stash::{Player, raw};
use super::wheels::asks;
use super::*;
use crate::homes::page::{Desk, desk};
use crate::wear::{self, Wish};
use seventh_house::dealer::{self, Buy, Showroom};
use seventh_house::loot::{Bag, Kit, Loot, trunk};
use seventh_house::page::{FromPage, Mode, Said};
use seventh_house::plan::{Plan, Stash};
use seventh_house::sack::{self, At, BOOT, Give, Move, Pile, Pour, Where};
use seventh_house::talk::{self, HomeEdit, Id, Key, Put, SetAdmin, Site, VOID, What};
use seventh_house::{base64, vehicles};
use seventh_proto::condition::Condition;
use seventh_proto::look::{BAG, BOTTOM, SHIRT, SHOES, UNDERWEAR, Worn};
use seventh_proto::phone::Call;
use seventh_proto::roster::Ask;
use seventh_proto::wardrobe::{self, MAN, WOMAN};
use seventh_proto::{Look, Pose};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const GARAGE: [f32; 2] = [15.0, 0.0];

/// The page's last word on the loot: bills in the bag, and there.
fn sees(p: &Player) -> Option<(i64, i64)> {
    let last = p.told.lines().rev().find(|l| l.starts_with("{\"push\":\"loot\"") && !l.contains("\"loot\":null"))?;
    let v: Value = serde_json::from_str(last).unwrap();
    let n = |side: &str| v["loot"][side]["load"].as_array().unwrap().iter().map(|g| g["n"].as_i64().unwrap()).sum();
    Some((n("bag"), n("there")))
}

fn press(p: &mut Player, offer: &str) {
    p.until(offer, &mut |_| desk().offer.as_deref().is_some_and(|o| o.contains(offer)));
    for held in [false, true, false] {
        let _ = desk().act(held, b'E', true);
    }
}

/// A bag of loot laid in the storage of a home and in the boot of a vehicle, with another one who may
/// not, then may; and clothes taken off and put back, as the other one sees them. As
/// [`super::stash`], on a new database.
#[test]
#[ignore]
fn loot_and_clothes_over_a_server() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let who = |name: &str| {
        let who = env(name);
        let (ticket, id) = who.trim().split_once(' ').unwrap();
        (Config { server: env("SEVENTH_TEST_SERVER"), token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() }, id.parse::<i64>().unwrap())
    };
    let ((ana_cfg, ana_id), (beto_cfg, beto_id)) = (who("SEVENTH_TEST_ADMIN"), who("SEVENTH_TEST_OTHER"));
    let model = vehicles::sold().iter().flat_map(|c| &c.cars).filter(|c| trunk(c.id) > 0).min_by_key(|c| c.price).unwrap();
    let (model, price) = (model.id, model.price);
    let item = |slot: u8| wardrobe::pieces(slot, true).next().unwrap().item;
    let mut dressed = Look { model: MAN, man: true, ..Look::default() };
    [SHIRT, BOTTOM, SHOES].into_iter().for_each(|s| dressed.wear(s, Some(Worn { item: item(s), variant: 0 })));

    *desk() = Desk::new();
    let (shared, tx) = crate::net::start(&ana_cfg).unwrap();
    let mut g = world(&[]);
    g.bag = Some(Default::default());
    g.ground = Some(9.0);
    wear::tests::fitted(&mut g);
    let mut p = Player { g, m: Machine::new(&ana_cfg), shared, tx, told: String::new() };
    p.g.loaded_models.extend([MAN, WOMAN, model]);
    p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
    p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
    p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Change { id: ana_id, look: dressed } }).unwrap();
    p.until("dressed", &mut |p| p.shared.lock().unwrap().roster.as_ref().is_some_and(|r| r.characters.iter().any(|c| c.look == dressed)));
    p.tx.send(Outgoing::Ask { number: 2, ask: Ask::Play { id: ana_id } }).unwrap();
    desk().ready = true;
    p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
    p.until("an administrator", &mut |_| crate::homes::is_admin());
    let door = p.g.coords[&me(&p)];
    let ana_net = p.shared.lock().unwrap().my_id.unwrap();

    // The other one stands there too, a client without a game.
    let (theirs, tx) = crate::net::start(&beto_cfg).unwrap();
    let wait = |what: &str, is: &dyn Fn(&Shared) -> bool| {
        let begin = Instant::now();
        while !is(&theirs.lock().unwrap()) {
            assert!(begin.elapsed() < Duration::from_secs(10), "the other one: {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait("welcomed", &|s| s.state.is_welcomed());
    tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: beto_id } }).unwrap();
    wait("playing", &|s| s.playing.as_ref().is_some_and(|c| c.id == beto_id));
    let stand = |at: [f32; 3]| {
        tx.send(Outgoing::Move(Pose { pos: at, ..Pose::default() })).unwrap();
        std::thread::sleep(Duration::from_millis(300));
    };
    stand(door);
    raw(&theirs, &tx, 1, talk::HELLO, &json!({ "sacks": true })).unwrap();
    let ana_look = || theirs.lock().unwrap().remotes.get(&ana_net).and_then(|r| r.look);

    // A bag and bills in it: on her back for the other one, not in the look that is kept.
    asks::<Value>(&p, 10, "admin.money", &json!({ "amount": price + 1_000, "bank": true })).unwrap();
    asks::<Value>(&p, 11, sack::GIVE, &Give { bag: Some(Bag::Sport), loot: Some((Loot::Bills, 20)), tool: None }).unwrap();
    let on_back = wardrobe::sack(Bag::Sport as u8, true);
    assert!(on_back.is_some());
    p.until("the bag on her back", &mut |_| ana_look().is_some_and(|l| l.worn[BAG as usize].map(|w| w.item) == on_back));
    p.until("her own kit", &mut |p| p.shared.lock().unwrap().kit.load.n(Loot::Bills) == 20);
    assert_eq!(p.m.body.look().worn[BAG as usize], dressed.worn[BAG as usize]);

    // Clothes off one by one, and back on as they were.
    let is = |slot: u8, on: bool| ana_look().is_some_and(|l| if on { l.worn[slot as usize] == dressed.worn[slot as usize] } else { l.is_bare(slot) && l.allowed() && !l.is_bare(UNDERWEAR) });
    for slot in [SHIRT, BOTTOM, SHOES] {
        wear::ask(Wish::Turn(slot));
        p.until("taken off", &mut |_| is(slot, false));
    }
    assert!([SHIRT, BOTTOM, SHOES].iter().all(|&s| is(s, false)));
    wear::ask(Wish::Turn(SHIRT));
    p.until("one back on", &mut |_| is(SHIRT, true) && is(BOTTOM, false));
    wear::ask(Wish::AllOn);
    p.until("all back on", &mut |_| [SHIRT, BOTTOM, SHOES].iter().all(|&s| is(s, true)));

    // A home with a storage and a garage.
    let at = |by: [f32; 2], turn: f32| [door[0] + by[0], door[1] + by[1], 9.0, turn];
    let mut plan = Plan::default();
    plan.stashes = vec![Stash { at: [plan.entry[0], plan.entry[1] + 300] }];
    let data = plan.write();
    let put = Put { what: What::Shell { id: 0, name: "Studio".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    raw(&p.shared, &p.tx, 900_001, talk::PUT, &put).unwrap();
    let site = Site { garage: Some(at(GARAGE, 0.0)), exit: Some(at([15.0, 12.0], 1.0)), ..Site::default() };
    let home = HomeEdit { id: 0, shell: 1, door: at([0.0, 0.0], 0.0), name: "Le Phare".into(), about: String::new(), price: 500, base: Some(false), tier: None, site: Some(site), rent: None, sale: None, block: None };
    raw(&p.shared, &p.tx, 900_002, talk::HOME_PUT, &home).unwrap();
    p.until("for sale", &mut |_| desk().offer.is_some());
    p.page(3, FromPage::HomeBuy { id: 1, card: true }).unwrap();
    desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::HomeEnter { id: 1 } }).unwrap(), &mut 0);
    let void = |p: &Player| (p.g.coords[&me(p)][0] - VOID[0]).abs() < 100.0;
    p.until("in it", &mut |p| void(p) && desk().offer.as_deref() == Some("Sortir"));
    let who = me(&p);
    p.g.coords.get_mut(&who).unwrap()[1] += 3.0;
    press(&mut p, "Ouvrir le stockage");
    p.until("its loot", &mut |p| desk().mode() == Mode::Stash && sees(p) == Some((20, 0)));
    p.page(10, FromPage::LootMove { what: Loot::Bills, n: 4, take: false }).unwrap();
    p.until("laid", &mut |p| sees(p) == Some((16, 4)));
    p.page(11, FromPage::LootPour { take: false }).unwrap();
    p.until("all of it", &mut |p| sees(p) == Some((0, 20)));

    // The other one: not from the street, not without the keys; then with them, and she sees it.
    let here = Where::Home(1);
    assert!(raw(&theirs, &tx, 2, sack::GET, &At { at: here }).is_err());
    assert!(raw(&theirs, &tx, 3, sack::POUR, &Pour { at: here, take: true }).is_err());
    let admin = |p: &Player, n: u32, on: bool| raw(&p.shared, &p.tx, n, talk::ADMIN_SET, &SetAdmin { who: "Beto".into(), on }).unwrap();
    admin(&p, 900_003, true);
    let give = Give { bag: Some(Bag::Small), ..Give::default() };
    tx.send(Outgoing::Call(Call { number: 50, route: sack::GIVE.into(), body: serde_json::to_string(&give).unwrap() })).unwrap();
    wait("a bag of their own", &|s| s.kit.bag == Some(Bag::Small));
    admin(&p, 900_004, false);
    raw(&p.shared, &p.tx, 900_005, talk::KEY_GIVE, &Key { home: 1, who: "Beto".into() }).unwrap();
    raw(&theirs, &tx, 4, talk::ENTER, &Id { id: 1 }).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    stand([VOID[0], VOID[1], VOID[2] + 1.0]);
    let pile: Pile = serde_json::from_value(raw(&theirs, &tx, 5, sack::GET, &At { at: here }).unwrap()).unwrap();
    assert_eq!((pile.load.n(Loot::Bills), pile.take), (20, Some(true)));
    raw(&theirs, &tx, 6, sack::MOVE, &Move { at: here, what: Loot::Bills, n: 2, take: true }).unwrap();
    wait("in their bag", &|s| s.kit.load.n(Loot::Bills) == 2);
    p.until("the screen follows", &mut |p| sees(p) == Some((0, 18)));
    p.page(12, FromPage::LootMove { what: Loot::Bills, n: 10, take: true }).unwrap();
    p.until("taken back", &mut |p| sees(p) == Some((10, 8)));
    desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::Close {} }).unwrap(), &mut 0);
    raw(&theirs, &tx, 7, talk::LEAVE, &json!(null)).unwrap();

    // Out, and a vehicle of her own out of the garage.
    p.g.coords.get_mut(&who).unwrap()[1] -= 3.0;
    press(&mut p, "Sortir");
    p.until("out of it", &mut |p| !void(p) && p.m.phase == Phase::Freeroam);
    let room: Showroom = asks(&p, 12, dealer::BUY, &Buy { id: model, price, home: 1, card: true }).unwrap();
    assert_eq!(room.cars.len(), 1);
    let who = me(&p);
    p.g.coords.insert(who, [door[0] + GARAGE[0], door[1] + GARAGE[1], 10.0]);
    press(&mut p, "Sortir un véhicule");
    p.until("at the wheel", &mut |p| p.g.seated.contains_key(&me(p)));
    let car = p.g.seated[&me(&p)].0;
    p.until("shared", &mut |p| p.m.cars.net_of(car).is_some());
    let net = p.m.cars.net_of(car).unwrap();
    let begin = Instant::now();
    p.until("known as hers", &mut |_| begin.elapsed() > Duration::from_secs(3));

    // Behind it, on foot.
    let who = me(&p);
    p.g.seated.remove(&who);
    let [x, y, z] = p.g.coords[&car];
    p.g.headings.insert(car, 0.0);
    p.g.sizes.insert(model, ([-1.0, -2.5, -0.5], [1.0, 2.5, 1.0]));
    p.g.street = vec![crate::crowd::Near { handle: car, model, pos: [x, y, z], ..crate::street::tests::a_car() }];
    p.g.coords.insert(who, [x, y - 3.5, z]);
    stand([x + 2.0, y - 3.5, z]);
    press(&mut p, "Ouvrir le coffre");
    let boot = Where::Car(net);
    p.until("the boot", &mut |p| desk().mode() == Mode::Stash && sees(p) == Some((10, 0)));
    p.page(20, FromPage::LootMove { what: Loot::Bills, n: 7, take: false }).unwrap();
    p.until("laid in it", &mut |p| sees(p) == Some((3, 7)));
    assert!(raw(&theirs, &tx, 8, sack::GET, &At { at: boot }).unwrap_err().contains("pas à toi"));
    assert!(raw(&theirs, &tx, 9, sack::MOVE, &Move { at: boot, what: Loot::Bills, n: 1, take: true }).is_err());
    // Its lid stands open: whoever is there can reach in, and both see it.
    p.g.conditions.insert(car, Condition { open: 1 << BOOT, ..Condition::default() });
    let begin = Instant::now();
    p.until("the lid is told", &mut |_| begin.elapsed() > Duration::from_secs(2));
    let pile: Pile = serde_json::from_value(raw(&theirs, &tx, 10, sack::GET, &At { at: boot }).unwrap()).unwrap();
    assert_eq!((pile.load.n(Loot::Bills), pile.room), (7, trunk(model)));
    raw(&theirs, &tx, 11, sack::MOVE, &Move { at: boot, what: Loot::Bills, n: 1, take: false }).unwrap();
    p.until("it follows too", &mut |p| sees(p) == Some((3, 8)));
    p.page(21, FromPage::LootPour { take: false }).unwrap();
    p.until("the rest of it", &mut |p| sees(p) == Some((0, 11)));
    let told = |s: &Shared| s.homes.iter().any(|h| h.1.number == 0 && h.1.body.contains("\"bills\":11"));
    wait("told of it", &told);

    // The bag itself goes in the boot with what is in it: off her back for the other one, who may not wear it
    // over their own; they empty it there, and she takes it back.
    let worn = || ana_look().and_then(|l| l.worn[BAG as usize]).map(|w| w.item) == on_back;
    p.page(22, FromPage::LootMove { what: Loot::Bills, n: 5, take: true }).unwrap();
    p.until("five again", &mut |p| sees(p) == Some((5, 6)));
    p.page(23, FromPage::LootLay {}).unwrap();
    p.until("off her back", &mut |p| !worn() && p.shared.lock().unwrap().kit.bag.is_none());
    let pile = |n: u32| -> Pile { serde_json::from_value(raw(&theirs, &tx, n, sack::GET, &At { at: boot }).unwrap()).unwrap() };
    let there = pile(12);
    assert_eq!((there.sacks.len(), there.sacks[0].bag, there.sacks[0].load.n(Loot::Bills), there.load.n(Loot::Bills)), (1, Bag::Sport, 5, 6));
    let id = there.sacks[0].id;
    assert!(raw(&theirs, &tx, 13, sack::WEAR, &sack::Wear { sack: id, at: Some(boot) }).is_err(), "one bag on one back");
    raw(&theirs, &tx, 14, sack::EMPTY, &sack::Empty { sack: id, at: boot }).unwrap();
    let there = pile(15);
    assert_eq!((there.sacks[0].load.n(Loot::Bills), there.load.n(Loot::Bills)), (0, 11));
    p.page(24, FromPage::LootWear { id }).unwrap();
    p.until("on her back again", &mut |p| worn() && p.shared.lock().unwrap().kit.bag == Some(Bag::Sport));
    assert!(pile(16).sacks.is_empty());

    // On the ground: seen by whoever is near, taken by its owner alone.
    desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::Close {} }).unwrap(), &mut 0);
    raw(&p.shared, &p.tx, 900_010, sack::LAY, &sack::Lay { at: None }).unwrap();
    wait("a bag on the ground", &|s| s.homes.iter().any(|h| h.1.number == 0 && h.1.body.contains("\"bag\":") && h.1.body.contains("\"may\":false")));
    assert!(raw(&theirs, &tx, 17, sack::WEAR, &sack::Wear { sack: id, at: None }).is_err(), "not theirs");
    press(&mut p, "Reprendre ton sac");
    p.until("taken up", &mut |p| worn() && p.shared.lock().unwrap().kit.bag == Some(Bag::Sport));

    let kit = |s: &Shared| Kit::clone(&s.kit).load.n(Loot::Bills);
    assert_eq!((kit(&p.shared.lock().unwrap()), kit(&theirs.lock().unwrap())), (0, 1));
    for tx in [&p.tx, &tx] {
        tx.send(Outgoing::Bye).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
}
