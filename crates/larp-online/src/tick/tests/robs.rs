use super::acts::{both, join, me};
use super::stash::Player;
use super::wheels::asks;
use seventh_house::loot::{Bag, Load, Tool};
use seventh_house::rob::{self, Did, Scene, Shop, What, Work, flat};
use seventh_house::yas::{self, Buy, Gave, Seen, Sell, Ware};

const E: u8 = b'E';

fn goes(p: &mut Player, at: [f32; 4]) {
    p.g.ground = Some(at[2]);
    let who = me(p);
    p.g.coords.insert(who, [at[0], at[1], at[2] + 1.0]);
}

fn scene(p: &Player) -> Scene {
    p.shared.lock().unwrap().rob.as_deref().cloned().unwrap_or_default()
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

/// One of them works on a spot as their game would, with the time it takes.
fn works(a: &mut Player, b: &mut Player, n: &mut u32, spot: usize, ms: u128) -> Result<Did, String> {
    let work = Work::Spot { place: scene(a).place, spot: spot as u8 };
    *n += 2;
    asks::<serde_json::Value>(a, *n, rob::BEGIN, &work)?;
    wait(a, b, ms);
    asks(a, *n + 1, rob::END, &work)
}

/// The fence's goods, a jeweller's robbed by two, a vault without the drill and with it, and the
/// sale, to the dollar. On a new database where Ana has level 26 and 20,000 in hand, and is the
/// chief of a known group with 60,000 and Beto in it: `prep.py` of the trial's folder.
#[test]
#[ignore]
fn a_robbery_over_a_server() {
    let (mut a, mut b) = (join("SEVENTH_TEST_ADMIN"), join("SEVENTH_TEST_OTHER"));
    [&mut a, &mut b].into_iter().for_each(|p| {
        p.g.loaded_models.insert(seventh_house::catalogue::key("cs_yasmani_cabrera"));
        p.g.money = Some(0);
    });
    both(&mut a, &mut b, "their money", 15, &|a, b| cash(a) == 20_000 && cash(b) == 20_000);

    // At the fence's: a bag each, a tool refused under its level, the drill from the group.
    let refused = buy(&a, 10, Ware::Bag(Bag::Small), false).unwrap_err();
    assert!(refused.starts_with(yas::WHY), "from afar: {refused}");
    let at = a.shared.lock().unwrap().fence.expect("where he is");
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
    assert!(buy(&b, 15, Ware::Tool(Tool::Drill), true).unwrap_err().contains("rôle"));
    let spent = Bag::Small.sold().price;
    both(&mut a, &mut b, "paid", 10, &|a, b| cash(a) == 20_000 - spent && cash(b) == 20_000 && kit(a).bag.is_some() && kit(b).bag.is_some());

    // A jeweller's, the two of them at once, the first case by the game itself.
    let shop = rob::places().find(|p| p.shop == Shop::Jeweller).unwrap();
    for p in [&mut a, &mut b] {
        goes(p, [shop.at[0], shop.at[1], shop.at[2], 0.0]);
    }
    both(&mut a, &mut b, "the place, measured", 25, &|a, b| scene(a).place == shop.id && !scene(a).measure && scene(a) == scene(b));
    let spots = scene(&a).spots;
    assert!(spots.iter().all(|s| s.what == What::Case && flat([s.at[0], s.at[1], 0.0], shop.at) < rob::AROUND_M));
    goes(&mut a, spots[0].at);
    goes(&mut b, spots[1].at);
    a.until("the key", &mut |_| crate::rob::hand().text.is_some());
    a.until("the first case", &mut |p| {
        crate::rob::hand().act(!kit(p).load.is_empty() || p.g.frame % 400 > 2, E, true);
        !kit(p).load.is_empty() && p.shared.lock().unwrap().rob.as_ref().is_some_and(|s| s.left[0] == Some(Load::default()))
    });
    crate::rob::hand().act(false, E, true);
    let first = kit(&a).load;
    both(&mut a, &mut b, "told to the other", 5, &|a, b| scene(a) == scene(b) && scene(b).left[0] == Some(Load::default()));
    assert!(works(&mut a, &mut b, &mut 100, 0, 0).is_err(), "empty");
    let (mut n, mut m) = (200, 400);
    let mut theirs = Load::default();
    for i in 1..spots.len() {
        for turn in [i % 2 == 0, i % 2 == 1] {
            let (p, other, n) = if turn { (&mut a, &mut b, &mut n) } else { (&mut b, &mut a, &mut m) };
            goes(p, spots[i].at);
            wait(p, other, 300);
            if scene(p).left[i].is_none() {
                assert!(works(p, other, n, i, 0).unwrap_err().contains("Recommence"), "too soon");
                assert!(works(p, other, n, i, What::Case.open_ms().into()).unwrap().opened);
                both(p, other, "open for both", 5, &|a, b| scene(a).left[i].is_some() && scene(a) == scene(b));
            }
            let before = scene(p).left[i].clone().unwrap();
            if let Ok(did) = works(p, other, n, i, rob::HANDFUL_MS.into()) {
                did.load.0.iter().for_each(|(l, k)| theirs.add(*l, *k));
                both(p, other, "less for both", 5, &|a, b| scene(a) == scene(b) && scene(a).left[i].as_ref().unwrap().grams() == before.grams() - did.load.grams());
            }
        }
    }
    let mut bags = kit(&a).load;
    kit(&b).load.0.iter().for_each(|(l, k)| bags.add(*l, *k));
    first.0.iter().for_each(|(l, k)| theirs.add(*l, *k));
    assert_eq!(bags, theirs, "what was taken is in the bags, no more and no less");
    assert!((16_200..=22_500).contains(&bags.price()), "{}", bags.price());
    assert!([&a, &b].iter().all(|p| kit(p).load.grams() <= Bag::Small.room()));

    // A large bank: not without the drill, whoever asks.
    let bank = rob::places().find(|p| p.large).unwrap();
    for p in [&mut a, &mut b] {
        goes(p, [bank.at[0], bank.at[1], bank.at[2], 0.0]);
    }
    both(&mut a, &mut b, "the bank, measured", 25, &|a, b| scene(a).place == bank.id && !scene(a).measure && scene(a) == scene(b));
    let vault = scene(&a).spots.iter().position(|s| s.what == What::Vault).unwrap();
    let door = scene(&a).spots[vault].at;
    goes(&mut a, door);
    goes(&mut b, door);
    wait(&mut a, &mut b, 600);
    assert_eq!(works(&mut a, &mut b, &mut n, vault, 0).unwrap_err(), "rob: Il te faut une perceuse à coffre");

    // Sold, and with the group's money the drill.
    for p in [&mut a, &mut b] {
        goes(p, at);
    }
    wait(&mut a, &mut b, 800);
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
    buy(&a, 603, Ware::Tool(Tool::Drill), false).unwrap();
    assert_eq!(asks::<Seen>(&a, 604, yas::SEE, &()).unwrap().crew.unwrap().bank, Some(60_000 - Tool::Drill.sold().price));
    assert!(asks::<Gave>(&a, 605, yas::SELL, &Sell { what: None }).is_err(), "once only");

    // Through the door of the vault, and the bag is never more than full.
    goes(&mut a, door);
    goes(&mut b, door);
    wait(&mut a, &mut b, 800);
    works(&mut a, &mut b, &mut n, vault, 75_200).unwrap();
    both(&mut a, &mut b, "open for both", 5, &|a, b| scene(a).left[vault].is_some() && scene(a) == scene(b));
    assert_eq!(kit(&a).uses(Tool::Drill), Tool::Drill.uses() - 1);
    let whole = scene(&a).left[vault].clone().unwrap();
    assert!((159_000..=246_600).contains(&whole.price()));
    let full = loop {
        match works(&mut b, &mut a, &mut m, vault, rob::HANDFUL_MS.into()) {
            Ok(did) => assert!(!did.load.is_empty()),
            Err(why) => break why,
        }
    };
    assert!(full.contains("plein") && kit(&b).load.grams() <= Bag::Small.room(), "{full}");
    both(&mut a, &mut b, "less for both", 5, &|a, b| scene(a) == scene(b));
    assert_eq!(scene(&a).left[vault].as_ref().unwrap().grams() + kit(&b).load.grams(), whole.grams());
    assert!(a.m.rob.seen(&a.g) > 10 && b.m.rob.seen(&b.g) > 10, "real objects, in both games");
}
