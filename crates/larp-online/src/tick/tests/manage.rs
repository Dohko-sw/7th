use super::stash::{Player, raw};
use super::*;
use crate::homes::page::{Desk, desk};
use seventh_house::base64;
use seventh_house::manage::{self, After, Change};
use seventh_house::page::{FromPage, Mode};
use seventh_house::plan::{Plan, Stash};
use seventh_house::talk::{self, Get, HomeEdit, Id, Put, VOID, What};
use seventh_proto::roster::Ask;
use serde_json::{Value, json};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

const KIT: u32 = 0xD280_1C3F;
pub(super) const LONG: Duration = Duration::from_secs(60);

pub(super) fn join(who: &str) -> Player {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let who = env(who);
    let (ticket, id) = who.trim().split_once(' ').unwrap();
    let id: i64 = id.parse().unwrap();
    let cfg = Config { server: env("SEVENTH_TEST_SERVER"), token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() };
    *desk() = Desk::new();
    let (shared, tx) = crate::net::start(&cfg).unwrap();
    let mut g = world(&[]);
    g.bag = Some(Default::default());
    g.ground = Some(9.0);
    let mut p = Player { g, m: Machine::new(&cfg), shared, tx, told: String::new() };
    p.g.loaded_models.extend([seventh_proto::wardrobe::MAN, seventh_proto::wardrobe::WOMAN]);
    p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
    p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
    p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id } }).unwrap();
    desk().ready = true;
    p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
    p
}

pub(super) fn inside(p: &Player) -> bool {
    p.g.coords[&p.g.player.unwrap()][0] > VOID[0] - 500.0
}

/// The last list the page was given.
fn listed(p: &Player) -> Option<Value> {
    let last = p.told.lines().rev().find(|l| l.starts_with("{\"push\":\"places\""))?;
    serde_json::from_str::<Value>(last).ok()
}

/// What the owner does, in its own thread: the desk is one for each.
fn owner(go: &Receiver<()>, done: &Sender<()>) {
    let mut p = join("SEVENTH_TEST_OTHER");
    done.send(()).unwrap();
    go.recv_timeout(LONG).unwrap();
    p.until("for sale", &mut |_| desk().offer.is_some());
    p.page(1, FromPage::HomeBuy { id: 1, card: true }).unwrap();
    p.g.bag.as_mut().unwrap().stacks.push((KIT, 7, 5));
    p.until("told", &mut |p| p.shared.lock().unwrap().things_kept.is_some_and(|k| k.1));
    raw(&p.shared, &p.tx, 900_001, talk::ENTER, &Id { id: 1 }).unwrap();
    p.until("in it", &mut |p| inside(p) && desk().offer.as_deref() == Some("Sortir"));
    let me = p.g.player.unwrap();
    let way_out = p.g.coords[&me];
    p.g.coords.get_mut(&me).unwrap()[1] += 3.0;
    p.until("the prompt", &mut |_| desk().offer.as_deref() == Some("Ouvrir le stockage"));
    for held in [false, true, false] {
        let _ = desk().act(held, b'E', true);
    }
    p.until("the screen", &mut |p| desk().mode() == Mode::Stash && p.told.contains("\"push\":\"stash\""));
    p.page(2, FromPage::StashPut { what: json!({ "item": KIT, "n": 4 }) }).unwrap();
    assert!(raw(&p.shared, &p.tx, 900_002, manage::ALL, &After::default()).unwrap_err().contains("administrateurs"));
    let change = Change { id: 1, price: Some(1), ..Change::default() };
    assert!(raw(&p.shared, &p.tx, 900_003, manage::CHANGE, &change).unwrap_err().contains("administrateurs"));
    done.send(()).unwrap();

    // It changes around them: out at the door, told why, with nothing held any more.
    p.until("outside", &mut |p| !inside(p) && p.m.phase == Phase::Freeroam);
    p.until("told of it", &mut |p| {
        let net = p.shared.lock().unwrap();
        ["L'intérieur de ton logement « Le Phare » a changé.", "entre voir le nouveau"].iter().all(|t| net.chat.iter().any(|c| c.text.contains(t)))
    });
    assert_eq!(desk().mode(), Mode::None);
    p.until("the door again", &mut |_| desk().offer.as_deref() == Some("Le Cap"));
    raw(&p.shared, &p.tx, 900_004, talk::ENTER, &Id { id: 1 }).unwrap();
    p.until("in the new one", &mut |p| inside(p) && desk().offer.as_deref() == Some("Sortir"));
    assert_ne!(p.g.coords[&me], way_out, "the other plan begins elsewhere");
    let plan = |p: &Player, n, id| raw(&p.shared, &p.tx, n, talk::SHELL_GET, &Get { id, at: 0 });
    assert!(plan(&p, 900_005, 2).is_ok() && plan(&p, 900_006, 1).is_err());
    let kept = raw(&p.shared, &p.tx, 900_007, talk::STASH, &talk::StashGet::START).unwrap();
    assert_eq!(kept["items"], json!([[KIT, 4]]), "{kept}");
    done.send(()).unwrap();
    // Still there while the administrator looks at it.
    while go.try_recv().is_err() {
        let frame = p.g.frame;
        p.until("a frame", &mut |p| p.g.frame > frame);
        assert!(inside(&p) && p.m.phase == Phase::Freeroam);
    }
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(300));
}

/// An administrator finds the home a player lives in, and is in, and changes its name, its price
/// and its interior at once. As [`super::stash`], on a new database.
#[test]
#[ignore]
fn an_interior_changed_around_its_owner_over_a_server() {
    let (go, goes) = channel();
    let (done, is_done) = channel();
    let other = std::thread::spawn(move || owner(&goes, &done));
    is_done.recv_timeout(LONG).expect("the owner is there");
    let mut p = join("SEVENTH_TEST_ADMIN");
    p.until("an administrator", &mut |_| crate::homes::is_admin());
    let me = p.g.player.unwrap();
    let [x, y, _] = p.g.coords[&me];

    // Two interiors: in the second the storage is one point, and the way in is elsewhere.
    let mut one = Plan::default();
    one.stashes = vec![Stash { at: [one.entry[0], one.entry[1] + 300] }, Stash { at: [one.entry[0], one.entry[1] + 400] }];
    let mut two = Plan::default();
    two.entry[1] += 150;
    two.stashes = vec![Stash { at: [two.entry[0], two.entry[1] + 200] }];
    for (i, (plan, name)) in [(one, "Studio"), (two, "Loft")].into_iter().enumerate() {
        plan.check().unwrap();
        let data = plan.write();
        let put = Put { what: What::Shell { id: 0, name: name.into() }, at: 0, of: data.len(), data: base64::encode(&data) };
        assert_eq!(raw(&p.shared, &p.tx, 900_101 + i as u32, talk::PUT, &put).unwrap()["id"], i as i64 + 1);
    }
    let home = HomeEdit { id: 0, shell: 1, door: [x, y, 9.0, 0.0], name: "Le Phare".into(), about: String::new(), price: 500, base: None, tier: None, site: None, rent: None, sale: None, block: None };
    raw(&p.shared, &p.tx, 900_103, talk::HOME_PUT, &home).unwrap();
    go.send(()).unwrap();
    // The list is open meanwhile, and follows.
    desk().hear(&json!({ "n": 0, "route": "bases", "data": {} }).to_string(), &mut 0);
    p.until("the list", &mut |p| desk().mode() == Mode::Bases && listed(p).is_some_and(|l| l["places"][0]["name"] == "Le Phare"));
    p.until("who lives there, as it happens", &mut |p| {
        listed(p).is_some_and(|l| l["places"][0]["who"].as_str().is_some_and(|w| w.starts_with("Beto"))) || is_done.try_recv().is_ok()
    });
    is_done.recv_timeout(LONG).expect("the owner put something away");
    desk().hear(&json!({ "n": 0, "route": "bases", "data": {} }).to_string(), &mut 0);
    p.until("something is stored", &mut |p| listed(p).is_some_and(|l| l["places"][0]["stored"] == true && l["old"] == false));
    let room = p.page(3, FromPage::PlaceRoom { id: 2 }).unwrap();
    assert_eq!(room["stores"], 1);

    let change = Change { id: 1, name: Some("Le Cap".into()), price: Some(900), shell: Some(2), ..Change::default() };
    assert!(p.page(4, FromPage::PlaceSave { change: Change { price: Some(-1), ..change.clone() }, ready: None, photo: false }).unwrap_err().contains("prix"));
    p.page(5, FromPage::PlaceSave { change, ready: None, photo: false }).unwrap();
    p.until("the list follows", &mut |p| {
        listed(p).is_some_and(|l| {
            let h = &l["places"][0];
            (&h["name"], &h["price"], &h["inside"], &h["stored"]) == (&json!("Le Cap"), &json!(900), &json!("Loft"), &json!(true)) && h["who"].as_str().is_some_and(|w| w.starts_with("Beto"))
        })
    });
    is_done.recv_timeout(LONG).expect("the owner is in the new one");

    // To its door, then in it, without who lives there; and back.
    p.g.coords.insert(me, [x + 300.0, y, 10.0]);
    let at = std::time::Instant::now();
    p.until("somewhere else", &mut |_| at.elapsed() > Duration::from_secs(1));
    p.page(6, FromPage::PlaceGo { id: 1 }).unwrap();
    p.until("at the door", &mut |p| p.m.phase == Phase::Freeroam && (p.g.coords[&me][0] - x).abs() < 3.0);
    let at = std::time::Instant::now();
    p.until("known there", &mut |_| at.elapsed() > Duration::from_secs(1));
    p.page(7, FromPage::PlaceSee { id: 1, shell: None }).unwrap();
    p.until("in it", &mut |p| inside(p) && desk().offer.as_deref() == Some("Sortir"));
    assert!(p.shared.lock().unwrap().remotes.is_empty(), "alone");
    raw(&p.shared, &p.tx, 900_104, talk::LEAVE, &()).unwrap();
    p.until("back", &mut |p| !inside(p) && p.m.phase == Phase::Freeroam);
    go.send(()).unwrap();
    other.join().unwrap();
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(200));
}
