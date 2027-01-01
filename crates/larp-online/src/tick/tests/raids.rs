//! Two groups, their bases, the steps they pay for and the raids on them, over a real server.

use super::acts::{both, join, me};
use super::stash::{Player, raw};
use super::wheels::asks;
use crate::net::{ASK_TABLET, Outgoing};
use seventh_house::base64;
use seventh_house::loot::{Bag, KG, Loot};
use seventh_house::perks::Perk;
use seventh_house::plan::{Plan, Stash};
use seventh_house::raid::{self, LIVES, Phase as Part, Play, Tablet};
use seventh_house::talk::{self, HomeEdit, Put, VOID, What};
use seventh_proto::roster::{Ask, GroupAsk};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const DOORS: [[f32; 4]; 2] = [[40.0, 0.0, 9.0, 0.0], [300.0, 0.0, 9.0, 0.0]];

/// What no game can ask for, straight in the server's database (`SEVENTH_TEST_DB`).
fn sql(text: &str) {
    let code = "import sqlite3,sys; c=sqlite3.connect(sys.argv[1],timeout=10); c.executescript(sys.argv[2]); c.commit()";
    let db = std::env::var("SEVENTH_TEST_DB").expect("SEVENTH_TEST_DB");
    assert!(std::process::Command::new("python").args(["-I", "-c", code, &db, text]).status().unwrap().success(), "{text}");
}

fn group(a: &Player, number: u32, ask: GroupAsk) -> Result<(), String> {
    let number = ASK_TABLET + number;
    a.tx.send(Outgoing::Ask { number, ask: Ask::Group(ask) }).unwrap();
    let begin = Instant::now();
    loop {
        if let Some(s) = a.shared.lock().unwrap().tablet.iter().find(|s| s.1.number == number) {
            return if s.1.ok { Ok(()) } else { Err(s.1.body.clone()) };
        }
        assert!(begin.elapsed() < Duration::from_secs(10), "a group is not answered");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn play(p: &Player) -> Option<Play> {
    p.shared.lock().unwrap().raid.as_ref().map(|t| Play::clone(&t.play))
}

fn warned(p: &Player, title: &str) -> bool {
    p.shared.lock().unwrap().phone.iter().any(|s| s.number == 0 && s.body.contains(title))
}

fn of(p: &Player) -> i64 {
    p.shared.lock().unwrap().party.as_ref().and_then(|p| p.group.as_ref()).map_or(0, |g| g.id)
}

fn stands(p: &mut Player, at: [f32; 3]) {
    let who = me(p);
    p.g.coords.insert(who, at);
}

/// Long enough for the server to have them where they stand, or for walls to be built.
fn goes_on(a: &mut Player, b: &mut Player) {
    let begin = Instant::now();
    both(a, b, "a while", 5, &|_, _| begin.elapsed() > Duration::from_secs(2));
}

/// The steps of a base bought to the dollar, a group that is full, a raid won and one lost. As
/// [`super::stash`], on a new database, with its path in `SEVENTH_TEST_DB`.
#[test]
#[ignore]
fn raids_over_a_server() {
    let beto: i64 = std::env::var("SEVENTH_TEST_OTHER").unwrap().trim().split_once(' ').unwrap().1.parse().unwrap();
    sql(&format!("INSERT OR REPLACE INTO sacks VALUES ({beto}, {})", Bag::Large as i64));
    let mut a = join("SEVENTH_TEST_ADMIN");
    a.until("an administrator", &mut |_| crate::homes::is_admin());
    let mut b = join("SEVENTH_TEST_OTHER");
    for p in [&mut a, &mut b] {
        p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
    }

    // An interior with a storage point, and two bases with it.
    let mut plan = Plan::default();
    plan.stashes = vec![Stash { at: [plan.entry[0], plan.entry[1] + 600] }];
    let data = plan.write();
    let put = Put { what: What::Shell { id: 0, name: "Cave".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    raw(&a.shared, &a.tx, 900_001, talk::PUT, &put).unwrap();
    let mut homes = vec![];
    for (i, name) in ["La Cave", "Le Hangar"].into_iter().enumerate() {
        let edit = HomeEdit { id: 0, shell: 1, door: DOORS[i], name: name.into(), about: String::new(), price: 1_000, base: Some(true), tier: Some(1), site: None, rent: None, sale: Some(true), block: None };
        homes.push(raw(&a.shared, &a.tx, 900_002 + i as u32, talk::HOME_PUT, &edit).unwrap()["id"].as_i64().unwrap());
    }

    // Ana's group with Beto in it, who may not spend for it.
    group(&a, 1, GroupAsk::Create { name: "Nord".into() }).unwrap();
    both(&mut a, &mut b, "a group", 5, &|a, _| of(a) != 0);
    let nord = of(&a);
    group(&a, 2, GroupAsk::Invite { name: "Beto".into() }).unwrap();
    group(&b, 3, GroupAsk::Reply { group: nord, yes: true }).unwrap();
    asks::<Value>(&a, 10, "admin.money", &json!({ "amount": 900_000, "bank": true })).unwrap();
    asks::<Value>(&a, 11, "bank.group", &json!({ "group": nord, "amount": 2_000, "note": "" })).unwrap();
    asks::<Value>(&a, 12, "crew.buy", &json!({ "id": homes[0] })).unwrap();
    both(&mut a, &mut b, "told of the base", 5, &|a, b| [a, b].iter().all(|p| p.shared.lock().unwrap().crew.is_some_and(|c| (c.most, c.base) == (6, homes[0]))));
    let wants = |p: &Player, n: u32, perk: Perk, level: u8| asks::<Tablet>(p, n, raid::UNLOCK, &json!({ "perk": perk, "level": level }));
    let of_group = |p: &Player, n: u32| asks::<Value>(p, n, "crew.bank", &json!({})).unwrap();
    let first = Perk::Storage.steps()[0];
    println!("{:?}", wants(&b, 20, Perk::Storage, 1).unwrap_err());
    assert_eq!(wants(&a, 21, Perk::Storage, 1).unwrap_err(), "group: not enough money");
    asks::<Value>(&a, 22, "bank.group", &json!({ "group": nord, "amount": first.price, "note": "" })).unwrap();
    assert!(wants(&b, 23, Perk::Storage, 1).is_err(), "it may not, with the money there");
    println!("{:?}", wants(&a, 24, Perk::Storage, 2).unwrap_err());
    let had = of_group(&a, 25)["money"].as_i64().unwrap();
    let t = wants(&a, 26, Perk::Storage, 1).unwrap();
    assert_eq!((t.room, t.tree.iter().find(|n| n.id == Perk::Storage).unwrap().level), (1_300 * KG, 1));
    let bank = of_group(&a, 27);
    assert_eq!(bank["money"].as_i64().unwrap(), had - first.price);
    assert_eq!((bank["moves"][0]["kind"].as_str(), bank["moves"][0]["amount"].as_i64()), (Some("perk"), Some(-first.price)));
    assert!(wants(&a, 28, Perk::Storage, 1).is_err(), "not twice");
    asks::<Value>(&a, 29, "bank.group", &json!({ "group": nord, "amount": 200_000, "note": "" })).unwrap();
    println!("{:?}", wants(&a, 30, Perk::Storage, 2).unwrap_err());
    both(&mut a, &mut b, "told to the members", 5, &|_, b| warned(b, "Amélioration : Stockage"));

    // Six are all there may be.
    group(&b, 4, GroupAsk::Leave).unwrap();
    sql("INSERT INTO characters (id, account_id, name, model, created) SELECT 900 + n, (SELECT MIN(id) FROM accounts), 'Autre' || n, 1, 0 FROM (SELECT 1 n UNION SELECT 2 UNION SELECT 3 UNION SELECT 4 UNION SELECT 5);");
    sql(&format!("INSERT INTO group_members (character_id, group_id, place) SELECT id, {nord}, id FROM characters WHERE id > 900"));
    assert_eq!(group(&a, 5, GroupAsk::Invite { name: "Beto".into() }).unwrap_err(), "group: full");
    sql("DELETE FROM group_members WHERE character_id > 900; DELETE FROM characters WHERE id > 900");

    // Beto's own group and base, with an alarm; loot in Ana's.
    group(&b, 6, GroupAsk::Create { name: "Sud".into() }).unwrap();
    both(&mut a, &mut b, "another group", 5, &|_, b| of(b) != 0 && of(b) != nord);
    let sud = of(&b);
    asks::<Value>(&a, 40, "bank.group", &json!({ "group": sud, "amount": 1_000 + Perk::Alarm.steps()[0].price, "note": "" })).unwrap();
    asks::<Value>(&b, 41, "crew.buy", &json!({ "id": homes[1] })).unwrap();
    sql(&format!("UPDATE crews SET fame = 30000 WHERE group_id = {sud}"));
    wants(&b, 42, Perk::Alarm, 1).unwrap();
    sql(&format!("INSERT INTO loot VALUES (3, {nord}, {}, 200), (3, {nord}, {}, 41)", Loot::Bills as i64, Loot::Gold as i64));
    let stored = |p: &Player, n: u32| asks::<Tablet>(p, n, raid::HOME, &()).unwrap();
    let weight = |bills: i64, gold: i64| bills * Loot::Bills.info().grams + gold * Loot::Gold.info().grams;
    assert_eq!(stored(&a, 43).used, weight(200, 41));

    // Beto raids hers. She hears of it once the storage is being looted: she has no alarm.
    let [x, y, z, _] = DOORS[0];
    stands(&mut b, [x + 1.0, y, z + 1.0]);
    goes_on(&mut a, &mut b);
    let start = |p: &Player, n: u32, home: i64| asks::<Value>(p, n, raid::START, &json!({ "home": home }));
    start(&b, 50, homes[0]).unwrap();
    both(&mut a, &mut b, "a raid", 5, &|_, b| play(b).is_some_and(|p| p.raids && p.phase == Part::On && p.lives == Some(LIVES)));
    assert!(play(&a).is_none() && !warned(&a, "Votre base est attaquée"));
    raw(&b.shared, &b.tx, 950_001, talk::ENTER, &json!({ "id": homes[0] })).unwrap();
    let point = play(&b).unwrap().points[0];
    assert!((point[0] - VOID[0]).abs() < 100.0, "{point:?}");
    // Nobody but a raider is let in, and the game is taken there by the server.
    both(&mut a, &mut b, "in it", 8, &|_, b| (b.g.coords[&me(b)][0] - VOID[0]).abs() < 100.0);
    goes_on(&mut a, &mut b);
    stands(&mut b, [point[0], point[1], point[2] + 1.0]);
    both(&mut a, &mut b, "she is told", 8, &|a, _| play(a).is_some_and(|p| !p.raids && p.defend) && warned(a, "Votre base est attaquée"));
    let begin = Instant::now();
    both(&mut a, &mut b, "looted", 110, &|_, b| play(b).is_some_and(|p| p.phase != Part::On));
    println!("held for {:?}", begin.elapsed());
    assert!((80..96).contains(&begin.elapsed().as_secs()));
    let took = play(&b).unwrap();
    println!("{:?} {:?}", took.took, took.mine);
    assert_eq!(took.mine, [(Loot::Bills, 10), (Loot::Gold, 2)]);
    both(&mut a, &mut b, "in his bag", 5, &|_, b| {
        let kit = b.shared.lock().unwrap().kit.clone();
        kit.load.n(Loot::Bills) == 10 && kit.load.n(Loot::Gold) == 2
    });
    assert_eq!(stored(&a, 51).used, weight(190, 39));
    raw(&b.shared, &b.tx, 950_002, talk::LEAVE, &Value::Null).unwrap();
    both(&mut a, &mut b, "out", 8, &|_, b| (b.g.coords[&me(b)][0] - x).abs() < 30.0);
    goes_on(&mut a, &mut b);
    stands(&mut b, [x + 150.0, y + 100.0, z + 1.0]);
    both(&mut a, &mut b, "won and lost", 12, &|a, b| play(b).is_some_and(|p| p.won == Some(true)) && play(a).is_some_and(|p| p.won == Some(false)));
    both(&mut a, &mut b, "over", 20, &|a, b| play(a).is_none() && play(b).is_none());
    stands(&mut b, [x + 1.0, y, z + 1.0]);
    goes_on(&mut a, &mut b);
    let why = start(&b, 52, homes[0]).unwrap_err();
    println!("{why}");
    assert!(why.contains("vient d'être pillée"));
    let t = stored(&a, 53);
    assert!(t.shield > 86_000 && t.raids[0].by == "Sud" && t.raids[0].took.len() == 2, "{:?}", t.raids);

    // Ana raids his: he is told at once, comes back, and she has no return left.
    let [x, y, z, _] = DOORS[1];
    stands(&mut a, [x + 1.0, y, z + 1.0]);
    goes_on(&mut a, &mut b);
    start(&a, 60, homes[1]).unwrap();
    both(&mut a, &mut b, "his alarm", 3, &|_, b| warned(b, "Votre base est attaquée") && play(b).is_some_and(|p| p.defend));
    asks::<Value>(&b, 61, raid::DEFEND, &Value::Null).unwrap();
    both(&mut a, &mut b, "he is back", 8, &|_, b| {
        let at = b.g.coords[&me(b)];
        (at[0] - x).hypot(at[1] - y) < 40.0
    });
    for n in 0..=LIVES {
        a.g.dead = true;
        both(&mut a, &mut b, "down", 6, &|a, _| play(a).is_none_or(|p| p.back.is_some() || p.lives.is_none()));
        a.g.dead = false;
        if n < LIVES {
            both(&mut a, &mut b, "outside", 15, &|a, _| play(a).is_some_and(|p| p.back.is_none() && p.lives == Some(LIVES - 1 - n)));
        }
    }
    both(&mut a, &mut b, "pushed back", 8, &|a, b| play(a).is_some_and(|p| p.won == Some(false)) && play(b).is_some_and(|p| p.won == Some(true)));
    let t = stored(&b, 62);
    assert!(t.shield == 0 && t.raids[0].by == "Nord" && t.raids[0].took.is_empty());
    both(&mut a, &mut b, "over too", 20, &|a, b| play(a).is_none() && play(b).is_none());
}
