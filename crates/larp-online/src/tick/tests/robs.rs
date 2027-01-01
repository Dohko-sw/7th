use super::acts::{both, join, me};
use super::stash::Player;
use super::wheels::asks;
use seventh_house::loot::{Bag, Tool};
use seventh_house::rob::{self, Did, Shop, Take};
use seventh_house::skies::{self, Skies, Turn};
use seventh_house::yas::{self, Buy, Gave, Seen, Sell, Ware};

fn goes(p: &mut Player, at: [f32; 4]) {
    p.g.ground = Some(at[2]);
    let who = me(p);
    p.g.coords.insert(who, [at[0], at[1], at[2] + 1.0]);
}

fn kit(p: &Player) -> seventh_house::loot::Kit {
    (*p.shared.lock().unwrap().kit).clone()
}

fn cash(p: &Player) -> i64 {
    p.g.money.unwrap()
}

fn buy(p: &Player, n: u32, what: Ware, card: bool) -> Result<Seen, String> {
    asks(p, n, yas::BUY, &Buy { what, card })
}

/// Time goes by for the two.
fn wait(a: &mut Player, b: &mut Player, ms: u128) {
    let begin = std::time::Instant::now();
    both(a, b, "time", 90, &|_, _| begin.elapsed().as_millis() > ms);
}

/// The fence's goods, what the game gives at a jeweller's taken by two into their bags, and the sale
/// to one of his people, to the dollar; then the hour and the weather, held for both. On a new database where Ana has level 26 and 20,000 in hand, and is the chief of a
/// known group with 60,000 and Beto in it: `prep.py` of the trial's folder.
#[test]
#[ignore]
fn a_robbery_over_a_server() {
    let (mut a, mut b) = (join("SEVENTH_TEST_ADMIN"), join("SEVENTH_TEST_OTHER"));
    [&mut a, &mut b].into_iter().for_each(|p| {
        p.g.loaded_models.insert(seventh_house::catalogue::key("cs_yasmani_cabrera"));
        p.g.money = Some(0);
    });
    both(&mut a, &mut b, "their money", 15, &|a, b| cash(a) == 20_000 && cash(b) == 20_000);

    // At the fence's: a bag each, a tool refused under its level, another sold no more.
    let refused = buy(&a, 10, Ware::Bag(Bag::Small), false).unwrap_err();
    assert!(refused.starts_with(yas::WHY), "from afar: {refused}");
    let at = a.shared.lock().unwrap().fence.him.expect("where he is");
    for p in [&mut a, &mut b] {
        goes(p, at);
    }
    both(&mut a, &mut b, "seen there", 10, &|a, b| a.m.fence.is_made() && b.m.fence.is_made());
    wait(&mut a, &mut b, 500);
    let seen: Seen = asks(&a, 11, yas::SEE, &()).unwrap();
    assert_eq!((seen.level, seen.crew.as_ref().map(|c| (c.tier, c.bank))), (26, Some((3, Some(60_000)))));
    buy(&a, 12, Ware::Bag(Bag::Small), false).unwrap();
    buy(&b, 13, Ware::Bag(Bag::Small), true).unwrap();
    assert!(buy(&b, 14, Ware::Tool(Tool::Crowbar), false).unwrap_err().contains("Niveau 5"));
    assert!(buy(&b, 15, Ware::Tool(Tool::Drill), true).unwrap_err().contains("n'en vend plus"));
    let spent = Bag::Small.sold().price;
    both(&mut a, &mut b, "paid", 10, &|a, b| cash(a) == 20_000 - spent && cash(b) == 20_000 && kit(a).bag.is_some() && kit(b).bag.is_some());

    // A jeweller's, the two of them at once: as much as it has, all in their bags.
    let shop = rob::places().find(|p| p.shop == Shop::Jeweller).unwrap();
    for p in [&mut a, &mut b] {
        goes(p, [shop.at[0], shop.at[1], shop.at[2], 0.0]);
        p.g.bag = Some(crate::bag::Bag { sacks: 1, ..Default::default() });
    }
    wait(&mut a, &mut b, 800);
    a.g.bag.as_mut().unwrap().loot = vec![(0xABCD_EF01, 2)];
    both(&mut a, &mut b, "from the game's bag to the player's", 10, &|a, _| !kit(a).load.is_empty() && a.g.bag.as_ref().unwrap().loot.is_empty());
    let mut theirs = kit(&a).load;
    let take = Take { items: vec![(0xABCD_EF01, 10)] };
    let mut n = 200;
    let why = 'all: loop {
        for p in [&a, &b] {
            n += 1;
            match asks::<Did>(p, n, rob::TAKE, &take) {
                Ok(did) => did.load.0.iter().for_each(|(l, k)| theirs.add(*l, *k)),
                Err(why) if why.contains("plein") => {}
                Err(why) => break 'all why,
            }
        }
        assert!(n < 400, "it never ends");
    };
    assert!(why.contains("vient d'être braqué"), "{why}");
    wait(&mut a, &mut b, 500);
    let mut bags = kit(&a).load;
    kit(&b).load.0.iter().for_each(|(l, k)| bags.add(*l, *k));
    assert_eq!(bags, theirs, "what was taken is in the bags, no more and no less");
    assert!(bags.price() <= shop.shop.most() && bags.price() > shop.shop.most() - 1_000, "{}", bags.price());

    // Sold to one of his people, whom the administrator puts near by.
    for p in [&mut a, &mut b] {
        goes(p, [shop.at[0] + 60.0, shop.at[1], shop.at[2], 0.0]);
    }
    wait(&mut a, &mut b, 800);
    assert!(asks::<Seen>(&a, 590, yas::SEE, &()).is_err() && asks::<serde_json::Value>(&b, 591, yas::HELP, &()).is_err());
    asks::<serde_json::Value>(&a, 592, yas::HELP, &()).unwrap();
    both(&mut a, &mut b, "his man", 10, &|a, b| [a, b].iter().all(|p| p.shared.lock().unwrap().fence.all().count() == 2));
    let pays = asks::<Seen>(&a, 600, yas::SEE, &()).unwrap().pays;
    let mut has = [0; 2];
    for (i, p) in [&a, &b].into_iter().enumerate() {
        let (had, load) = (cash(p), kit(p).load);
        let should: i64 = load.0.iter().map(|(l, k)| l.info().price * i64::from(*k) * pays / 100).sum();
        let gave: Gave = asks(p, 601 + i as u32, yas::SELL, &Sell { what: None }).unwrap();
        assert!((gave.paid - should).abs() <= load.0.len() as i64, "{} for {should}", gave.paid);
        has[i] = had + gave.paid;
    }
    both(&mut a, &mut b, "paid to the dollar", 10, &|a, b| [cash(a), cash(b)] == has && kit(a).load.is_empty() && kit(b).load.is_empty());
    assert!(asks::<Gave>(&a, 605, yas::SELL, &Sell { what: None }).is_err(), "once only");

    let turn = Turn { hour: Some(20), hold_hour: Some(true), weather: Some(6), hold_weather: Some(true) };
    assert!(asks::<Skies>(&b, 610, skies::TURN, &turn).is_err(), "no administrator");
    let is: Skies = asks(&a, 611, skies::TURN, &turn).unwrap();
    assert_eq!(is, Skies { minute: 1_200, hour_held: true, weather: 6, weather_held: true });
    let rain = seventh_proto::world::WEATHERS[6].1;
    both(&mut a, &mut b, "the same evening under the rain", 10, &|a, b| {
        [a, b].iter().all(|p| p.shared.lock().unwrap().sky.is_some_and(|s| s.to == rain && s.second_at(s.clock.wrapping_add(600_000)) / 60 == 1_200))
    });
}
