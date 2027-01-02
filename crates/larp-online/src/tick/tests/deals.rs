use super::acts::{both, join, me};
use super::stash::Player;
use super::wheels::asks;
use super::*;
use seventh_house::deal::{self, Buy, Prop, Seen};
use seventh_house::haul;
use seventh_house::loot::{Bag, Kit, Loot};
use seventh_house::sack::{self, Give};
use seventh_house::yas::{self, Ware};
use seventh_proto::phone::Call;

const THERE: [f32; 4] = [600.0, 600.0, 9.0, 0.0];

fn goes(p: &mut Player, at: [f32; 4]) {
    p.g.ground = Some(at[2]);
    let who = me(p);
    p.g.coords.insert(who, [at[0], at[1], at[2] + 1.0]);
}

fn wait(a: &mut Player, b: &mut Player, ms: u128) {
    let begin = std::time::Instant::now();
    both(a, b, "time", 90, &|_, _| begin.elapsed().as_millis() > ms);
}

fn kit(p: &Player) -> Kit {
    (*p.shared.lock().unwrap().kit).clone()
}

fn told(p: &Player) -> crate::deal::Told {
    p.shared.lock().unwrap().deal.clone()
}

fn buy(p: &Player, number: u32, what: Loot, n: u32, card: bool) -> Result<Seen, String> {
    asks(p, number, deal::BUY, &Buy { what, n, card })
}

/// As the editors' page asks for it.
fn keeps(p: &mut Player, number: u32, route: &str, all: &impl serde::Serialize) -> Result<(), String> {
    p.tx.send(Outgoing::Home(Call { number, route: route.into(), body: serde_json::to_string(all).unwrap() })).unwrap();
    let mut said = None;
    p.until("it is kept", &mut |p| {
        said = p.shared.lock().unwrap().homes.iter().find(|s| s.1.number == number).map(|s| s.1.clone());
        said.is_some()
    });
    said.filter(|s| !s.ok).map_or(Ok(()), |s| Err(s.body))
}

/// Jason and Lucia put there by an administrator, with a table and a packet; what is bought from
/// them to the dollar, out of one stock for the two; its delivery; and they go. On a new database
/// where each has 20,000 in hand: `prep.py` of the trial's folder.
#[test]
#[ignore]
fn drugs_over_a_server() {
    let (mut a, mut b) = (join("SEVENTH_TEST_ADMIN"), join("SEVENTH_TEST_OTHER"));
    let cash = |p: &Player| p.g.money.unwrap();
    for p in [&mut a, &mut b] {
        p.g.money = Some(0);
        p.g.loaded_models.extend([seventh_proto::wardrobe::JASON, seventh_proto::wardrobe::LUCIA]);
    }
    both(&mut a, &mut b, "their money", 15, &|a, b| cash(a) == 20_000 && cash(b) == 20_000);
    assert!(told(&b).pair.is_none() && asks::<Seen>(&b, 9, deal::SEE, &()).is_err());
    for p in [&mut a, &mut b] {
        goes(p, THERE);
    }
    wait(&mut a, &mut b, 800);
    let (jason, lucia) = (deal::Who::Jason, deal::Who::Lucia);
    assert!(asks::<serde_json::Value>(&b, 10, deal::PUT, &jason).is_err(), "no administrator");
    asks::<serde_json::Value>(&a, 11, deal::PUT, &jason).unwrap();
    let prop = |what, x: f32| Prop { what, at: [THERE[0] + x, THERE[1] + 1.0, 9.0], turn: 0.0 };
    both(&mut a, &mut b, "they are there", 10, &|a, b| [a, b].iter().all(|p| p.m.deal.there(&p.g) == (2, 0)));
    assert!(keeps(&mut b, 0x50_0001, deal::DRESS, &[prop(3, 2.0)]).is_err(), "no administrator");
    assert!(keeps(&mut a, 0x50_0002, deal::DRESS, &[prop(3, 90.0)]).unwrap_err().contains("trop loin"));
    keeps(&mut a, 0x50_0003, deal::DRESS, &[prop(42, 2.0), prop(3, 3.0)]).unwrap();
    both(&mut a, &mut b, "and what lies around them", 10, &|a, b| [a, b].iter().all(|p| p.m.deal.there(&p.g) == (2, 2)));
    goes(&mut a, [THERE[0] + 2.0, THERE[1] - 1.0, 9.0, 1.0]);
    wait(&mut a, &mut b, 800);
    asks::<serde_json::Value>(&a, 12, deal::PUT, &lucia).unwrap();
    both(&mut a, &mut b, "she moved", 10, &|a, b| [a, b].iter().all(|p| told(p).pair.is_some_and(|[j, l]| j[0] == THERE[0] && l[0] == THERE[0] + 2.0)));

    // Without a bag, by card, then as it has to be.
    let full = deal::full(Loot::Weed);
    assert_eq!(asks::<Seen>(&b, 20, deal::SEE, &()).unwrap().stock.n(Loot::Weed), full);
    assert!(buy(&b, 21, Loot::Weed, 1, false).unwrap_err().contains(deal::NO_BAG));
    asks::<serde_json::Value>(&a, 22, sack::GIVE, &Give { bag: Some(Bag::Sport), ..Give::default() }).unwrap();
    let him = b.shared.lock().unwrap().fence.him.expect("where the fence is");
    goes(&mut b, him);
    wait(&mut a, &mut b, 800);
    asks::<yas::Seen>(&b, 23, yas::BUY, &yas::Buy { what: Ware::Bag(Bag::Small), card: false }).unwrap();
    assert!(buy(&b, 24, Loot::Weed, 1, false).unwrap_err().starts_with(deal::WHY), "from afar");
    goes(&mut b, THERE);
    both(&mut a, &mut b, "their bags", 10, &|a, b| kit(a).bag.is_some() && kit(b).bag.is_some());
    wait(&mut a, &mut b, 800);
    let had = 20_000 - Bag::Small.sold().price;
    assert!(buy(&b, 25, Loot::Weed, 1, true).unwrap_err().contains("espèces"));
    assert!(buy(&b, 26, Loot::Weed, 10_000, false).is_err());
    assert_eq!(buy(&b, 27, Loot::Weed, 5, false).unwrap().stock.n(Loot::Weed), full - 5);
    let paid = 5 * deal::asks(Loot::Weed);
    both(&mut a, &mut b, "paid to the dollar", 10, &|_, b| cash(b) == had - paid && kit(b).load.n(Loot::Weed) == 5);
    both(&mut a, &mut b, "the other one sees what is left", 10, &|a, _| told(a).stock.is_some_and(|s| s.stock.n(Loot::Weed) == full - 5));

    // One stock for the two of them.
    let coke = deal::full(Loot::Coke);
    buy(&a, 30, Loot::Coke, coke - 2, false).unwrap();
    assert!(buy(&b, 31, Loot::Coke, 3, false).unwrap_err().starts_with(deal::WHY));
    assert_eq!(buy(&b, 32, Loot::Coke, 2, false).unwrap().stock.n(Loot::Coke), 0);
    assert!(buy(&a, 33, Loot::Coke, 1, false).is_err(), "none left");
    buy(&b, 34, Loot::Joint, 10, false).unwrap();
    let spent = paid + 2 * deal::asks(Loot::Coke) + 10 * deal::asks(Loot::Joint);
    both(&mut a, &mut b, "one of the new ones", 10, &|a, b| {
        cash(a) == 20_000 - i64::from(coke - 2) * deal::asks(Loot::Coke) && cash(b) == had - spent && kit(b).load.n(Loot::Joint) == 10
    });

    // It is sold by delivering it.
    let drop = [THERE[0] + 360.0, THERE[1], THERE[2]];
    keeps(&mut a, 0x50_0004, haul::DROPS_PUT, &[haul::Drop { id: 0, at: drop }]).unwrap();
    let bank = |p: &Player, n: u32| asks::<serde_json::Value>(p, n, "bank", &()).unwrap()["money"].as_i64().unwrap();
    let load = kit(&b).load;
    let worth = bank(&b, 41) + haul::pays(load.price());
    asks::<haul::Sight>(&b, 42, haul::MAKE, &haul::Order { load, by: haul::By::Bag, pay: haul::Pay::Card }).unwrap();
    wait(&mut a, &mut b, 500);
    goes(&mut b, [drop[0], drop[1], drop[2], 0.0]);
    both(&mut a, &mut b, "delivered", 30, &|_, b| kit(b).load.is_empty());
    assert!((bank(&b, 43) - worth).abs() <= 2);

    goes(&mut b, THERE);
    asks::<serde_json::Value>(&a, 50, deal::AWAY, &()).unwrap();
    both(&mut a, &mut b, "they are gone", 15, &|a, b| [a, b].iter().all(|p| told(p).pair.is_none() && p.m.deal.there(&p.g) == (0, 0)));
}
