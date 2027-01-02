use super::manage::{LONG, inside, join};
use super::stash::{Player, raw};
use super::*;
use crate::homes::page::desk;
use seventh_house::base64;
use seventh_house::food::{DISH, Lot, find};
use seventh_house::page::{FromPage, Mode};
use seventh_house::plan::{Item, Plan};
use seventh_house::talk::{self, Id, Key, Put, VOID, What};
use serde_json::Value;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const APPLE: u32 = 0xF768_0B7A;
const MILK: u32 = 1;
const EGGS: u32 = 4;

/// The page's last word on the fridge: so many of a food in it, and on the player.
fn sees(p: &Player, item: u32) -> Option<(i64, i64)> {
    let last = p.told.lines().rev().find(|l| l.starts_with("{\"push\":\"fridge\""))?;
    let v: Value = serde_json::from_str(last).unwrap();
    let n = |side: &str| v["fridge"][side].as_array().unwrap().iter().filter(|f| f["id"] == item).map(|f| f["n"].as_i64().unwrap()).sum();
    Some((n("foods"), n("me")))
}

/// Goes in, and opens what is there with the key.
fn opens(p: &mut Player, x: f32, prompt: &str) {
    if !inside(p) {
        p.until("the door", &mut |_| desk().offer.is_some());
        raw(&p.shared, &p.tx, 900_010, talk::ENTER, &Id { id: 1 }).unwrap();
        p.until("in it", &mut |p| inside(p) && desk().offer.as_deref() == Some("Sortir"));
    }
    let me = p.g.player.unwrap();
    let z = p.g.coords[&me][2];
    p.g.coords.insert(me, [VOID[0] + x, VOID[1] + 1.27, z]);
    p.g.headings.insert(me, 0.0);
    p.until(prompt, &mut |_| desk().offer.as_deref() == Some(prompt));
    for held in [false, true, false] {
        let _ = desk().act(held, b'E', true);
    }
    p.until("the screen", &mut |p| desk().mode() == Mode::Fridge && sees(p, MILK).is_some());
}

fn bag(p: &Player) -> i64 {
    p.g.bag.as_ref().unwrap().stacks.iter().filter(|s| s.0 == APPLE).map(|s| s.2).sum()
}

/// Until the other has done its part. Nothing of this one goes on meanwhile: what moves a bag is one
/// for the whole program, and there are two games in it here.
fn wait(go: &Receiver<()>) {
    go.recv_timeout(LONG).expect("the other one");
}

/// Who has a double of the keys, in a thread of its own: the desk is one for each.
fn friend(go: &Receiver<()>, done: &Sender<()>) {
    let mut p = join("SEVENTH_TEST_OTHER");
    done.send(()).unwrap();
    wait(go);
    opens(&mut p, 0.0, "Ouvrir le frigo");
    assert_eq!((sees(&p, MILK), sees(&p, APPLE)), (Some((2, 0)), Some((4, 0))));
    p.g.facts.health = Some(0.5);
    p.page(2, FromPage::FridgeEat { item: MILK }).unwrap();
    p.until("better", &mut |p| p.g.facts.health.is_some_and(|h| (h - 0.5 - find(MILK).unwrap().health as f32 / 100.0).abs() < 0.001));
    assert_eq!(sees(&p, MILK), Some((1, 0)));
    p.page(3, FromPage::FridgeTake { item: APPLE, n: 3 }).unwrap();
    p.until("in the bag", &mut |p| bag(p) == 3 && sees(p, APPLE) == Some((1, 3)));
    done.send(()).unwrap();
    wait(go);
    // The owner cooked with the last milk, and ate the dish: the screen that is open followed.
    p.until("it followed", &mut |p| sees(p, MILK) == Some((0, 0)) && sees(p, DISH) == Some((0, 0)));
    p.page(4, FromPage::FridgePut { item: APPLE, n: 2 }).unwrap();
    p.until("put in", &mut |p| bag(p) == 1 && sees(p, APPLE) == Some((3, 1)));
    done.send(()).unwrap();
    wait(go);
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(300));
}

/// Two who live in one home share its fridge: one does the shopping and cooks, the other eats,
/// takes and puts in, and each screen follows. As [`super::stash`], on a new database.
#[test]
#[ignore]
fn a_fridge_over_a_server() {
    let (go, goes) = channel();
    let (done, is_done) = channel();
    let other = std::thread::spawn(move || friend(&goes, &done));
    is_done.recv_timeout(LONG).expect("the other is there");
    let mut p = join("SEVENTH_TEST_ADMIN");
    p.until("an administrator", &mut |_| crate::homes::is_admin());
    let ours = |model: &str, x| Item { model: seventh_house::catalogue::all().iter().find(|o| o.model == model).unwrap().key, at: [x, 200, 0], turn: 0 };
    let data = Plan { items: vec![ours("7th_kitchen_fridge", 0), ours("7th_kitchen_hob_pale", -200)], ..Plan::default() }.write();
    let put = Put { what: What::Shell { id: 0, name: "Studio".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    assert_eq!(raw(&p.shared, &p.tx, 900_001, talk::PUT, &put).unwrap()["id"], 1);
    desk().hear(&serde_json::to_string(&seventh_house::page::Said { n: 0, what: FromPage::ShellPlace { id: 1 } }).unwrap(), &mut 0);
    p.until("the form", &mut |_| desk().mode() == Mode::HomeEdit);
    p.page(2, FromPage::HomeSave { id: 0, shell: 1, name: "Le Phare".into(), about: String::new(), price: 500, here: true, base: false, tier: None, rent: None, sale: None, block: None }).unwrap();
    p.until("for sale", &mut |_| desk().offer.is_some());
    p.page(3, FromPage::HomeBuy { id: 1, card: true }).unwrap();
    raw(&p.shared, &p.tx, 900_002, talk::KEY_GIVE, &Key { home: 1, who: "Beto".into() }).unwrap();

    opens(&mut p, 0.0, "Ouvrir le frigo");
    let lot = |item, n| Lot { item, n };
    let many = vec![lot(APPLE, 70)];
    assert!(p.page(4, FromPage::FridgeBuy { basket: many, card: true }).is_err(), "more than it holds");
    p.page(5, FromPage::FridgeBuy { basket: vec![lot(MILK, 2), lot(EGGS, 1), lot(APPLE, 4)], card: true }).unwrap();
    p.until("the order", &mut |p| sees(p, APPLE) == Some((4, 0)) && sees(p, MILK) == Some((2, 0)));
    go.send(()).unwrap();
    wait(&is_done);
    p.until("what the other took", &mut |p| sees(p, MILK) == Some((1, 0)) && sees(p, APPLE) == Some((1, 0)));
    // No piece twice.
    assert!(p.page(6, FromPage::FridgeTake { item: APPLE, n: 2 }).is_err());
    assert_eq!(bag(&p), 0);

    desk().hear(&serde_json::to_string(&seventh_house::page::Said { n: 0, what: FromPage::Close {} }).unwrap(), &mut 0);
    p.until("shut", &mut |_| desk().mode() == Mode::None);
    opens(&mut p, -2.0, "Cuisiner");
    p.page(8, FromPage::FridgeCook { foods: vec![MILK, EGGS] }).unwrap();
    p.until("a dish", &mut |p| sees(p, DISH) == Some((1, 0)) && sees(p, MILK) == Some((0, 0)) && sees(p, EGGS) == Some((0, 0)));
    p.page(9, FromPage::FridgeEat { item: DISH }).unwrap();
    go.send(()).unwrap();
    wait(&is_done);
    p.until("put in by the other", &mut |p| sees(p, APPLE) == Some((3, 0)));
    go.send(()).unwrap();
    other.join().unwrap();
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(300));
}
