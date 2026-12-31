use super::*;
use crate::chest::{self, Next, Wants};
use seventh_house::catalogue::{find, key};
use seventh_house::plan::{Item, Stash};
use seventh_house::talk::{HasNow, Laid, Moved, StashGet, StashNow, StashPage};
use seventh_proto::things::{Stack, Things};

const KIT: u32 = 0xD280_1C3F;
const PISTOL: u32 = 0x362C_337E;

/// In the home, a storage point three metres from its entry.
fn inside(home: Home) -> Run {
    let mut r = Run::new(false);
    r.push(&Push::Homes(vec![home]));
    r.push(&Push::Inside { home: 4, shell: 7, rev: 2, as_: As::Owner });
    let get = r.call(talk::SHELL_GET);
    let mut plan = Plan::default();
    plan.stashes = vec![Stash { at: [plan.entry[0], plan.entry[1] + 300] }];
    let data = plan.write();
    r.answer(&get, &Piece { at: 0, of: data.len(), data: base64::encode(&data), rev: 2 });
    r.until("inside", |r| r.h.step == Step::In);
    r.frames(40);
    r
}

fn walk(r: &mut Run, y: f32) {
    let me = r.g.player.unwrap();
    r.g.coords.get_mut(&me).unwrap()[1] += y;
    r.frames(2);
}

fn offer() -> Option<String> {
    desk().offer.clone()
}

fn page(items: Vec<(u32, i64)>, weapons: Vec<Laid>, more: bool) -> StashPage {
    StashPage { home: 4, take: true, items, weapons, more }
}

/// What the page was told last of the storage.
fn seen(told: &str) -> (i64, i64, bool) {
    let last = told.rfind("{\"push\":\"stash\"").unwrap_or_else(|| panic!("no storage in {told}"));
    let v = serde_json::Deserializer::from_str(&told[last..]).into_iter::<Value>().next().unwrap().unwrap();
    let n = |side: &str| v["stash"][side].as_array().unwrap().iter().map(|g| g["n"].as_i64().unwrap()).sum();
    (n("me"), n("there"), v["stash"]["whole"].as_bool().unwrap())
}

#[test]
fn a_chest_opens_from_beside_it_on_its_own_storey() {
    use super::super::stash::{CHESTS, at_chest};
    for name in CHESTS {
        assert!(find(key(name)).is_some(), "{name} is not in the catalogue");
    }
    let chest = |x| Item { model: key(CHESTS[0]), at: [x, 0, 0], turn: 0 };
    let up = Plan { items: vec![chest(1_000)], ..Plan::default() };
    let mut plan = Plan { entry: [100, 0], items: vec![chest(300), Item { model: 1, at: [600, 0, 0], turn: 0 }], ..Plan::default() };
    plan.put(1, up);
    let floor = [51.0, 20.0, 300.0];
    let rise = plan.base(1) as f32 / 100.0;
    let at = |x: f32, z: f32| at_chest(&plan, floor, [50.0 + x, 20.0, 300.0 + z]);
    assert!(at(3.0, 1.0) && at(4.4, 1.0) && !at(5.0, 1.0) && !at(6.0, 1.0));
    assert!(at(10.0, rise + 1.0) && !at(10.0, 1.0) && !at(3.0, rise + 1.0));
}

#[test]
fn a_storage_point_is_used_from_its_circle_on_its_storey() {
    use super::super::stash::{circles, is_here};
    let up = Plan { stashes: vec![Stash { at: [1_000, 0] }], ..Plan::default() };
    let mut plan = Plan { entry: [100, 0], stashes: vec![Stash { at: [300, 0] }], ..Plan::default() };
    plan.put(1, up);
    let floor = [51.0, 20.0, 300.0];
    let rise = plan.base(1) as f32 / 100.0;
    let at = |x: f32, z: f32| is_here(&plan, floor, [50.0 + x, 20.0, 300.0 + z]);
    assert!(at(3.0, 1.0) && at(3.8, 1.0) && !at(4.0, 1.0) && !at(2.0, 1.0));
    assert!(at(10.0, rise + 1.0) && !at(10.0, 1.0) && !at(3.0, rise + 1.0));
    assert_eq!(circles(&plan, floor, floor), [(0, floor), (-1, [53.0, 20.0, 300.0]), (-2, [60.0, 20.0, 300.0 + rise])]);
    // The nearest ones, as many as there may be.
    plan.stashes = (0..20).map(|i| Stash { at: [i * 100, 0] }).collect();
    let all = circles(&plan, floor, [69.0, 20.0, 301.0]);
    assert_eq!((all.len(), all[0].0, all[1].0), (MARKS, 0, -20));
}

#[test]
fn the_prompt_is_there_in_the_circle_alone_and_for_those_who_may() {
    let key = Home { key: true, ..home(Owner::Other) };
    let base = Home { base: true, mine: true, ..home(Owner::Free) };
    for (who, may) in [(home(Owner::Me), true), (key, true), (base, true), (home(Owner::Other), false)] {
        let mut r = inside(who);
        assert_eq!(r.h.marks.len(), 1 + may as usize);
        assert_eq!(offer().as_deref(), Some("Sortir"));
        for (y, there) in [(1.7, false), (0.4, may), (0.9, may), (1.2, false), (-1.0, may)] {
            walk(&mut r, y);
            assert_eq!(offer().as_deref(), there.then_some("Ouvrir le stockage"), "{y}");
        }
        r.act();
        assert_eq!(r.out.iter().any(|c| c.route == talk::STASH), may);
    }
}

#[test]
fn the_screen_shows_both_sides_and_follows_what_changes() {
    let mut r = inside(home(Owner::Me));
    walk(&mut r, 3.0);
    r.act();
    let get = r.call(talk::STASH);
    assert_eq!(serde_json::from_str::<StashGet>(&get.body).unwrap(), StashGet::START);
    assert_eq!(desk().mode(), Mode::None, "not before there is something to show");
    r.answer(&get, &page(vec![(KIT, 5), (9, 1)], vec![], true));
    assert_eq!(desk().mode(), Mode::Stash);
    let next = r.call(talk::STASH);
    assert_eq!(serde_json::from_str::<StashGet>(&next.body).unwrap(), StashGet { item: 9, ..StashGet::START });
    r.told();
    r.answer(&next, &page(vec![], vec![(3, PISTOL, Some(12)), (4, PISTOL, Some(12)), (6, PISTOL, None)], false));
    r.frames(2);
    let told = r.told();
    assert_eq!(seen(&told), (0, 9, true));
    assert!(told.contains("Trousse de soins") && told.contains("Objet inconnu"), "{told}");
    assert!(told.contains("\"id\":3,") && !told.contains("\"id\":4,"), "the same are one tile: {told}");
    assert_eq!(offer(), None);
    // What is on the player.
    let me = Things { stacks: [(KIT, Stack { slot: 7, n: 2 })].into(), ..Things::default() };
    r.h.owns(Some(&me));
    r.frame();
    assert_eq!(seen(&r.told()), (2, 9, true));
    r.h.owns(Some(&me));
    r.frame();
    assert!(!r.told().contains("stash"), "nothing new, nothing said");
    // Someone else takes the pistols, and lays kits in; another home's is not this one's.
    r.push(&Push::Stash { home: 4, now: StashNow { items: vec![(KIT, 8), (9, 0)], weapons: vec![], gone: vec![3, 4] } });
    r.push(&Push::Stash { home: 5, now: StashNow { items: vec![(KIT, 90)], ..StashNow::default() } });
    r.frame();
    assert_eq!(seen(&r.told()), (2, 9, true));
    r.page(0, FromPage::Close {});
    assert_eq!(desk().mode(), Mode::None);
    r.frames(2);
    assert_eq!(offer().as_deref(), Some("Ouvrir le stockage"));
}

#[test]
fn an_exchange_goes_once_and_a_no_brings_the_list_again() {
    let mut r = inside(home(Owner::Me));
    walk(&mut r, 3.0);
    r.act();
    let get = r.call(talk::STASH);
    r.answer(&get, &page(vec![(KIT, 5)], vec![], false));
    let take = |n: u32| FromPage::StashTake { what: serde_json::json!({ "item": KIT, "n": n }) };
    r.page(5, take(2));
    r.page(6, take(1));
    assert!(r.told().contains("attends"), "one at a time");
    assert_eq!(chest::next(r.now, (1, 4)), Next::Wants(Wants::Take(KIT, 2)));
    let (_, call) = chest::send((1, 4), false, None).unwrap();
    assert_eq!(call.route, talk::STASH_TAKE);
    let stack = HasNow { item: KIT, slot: 7, n: 2 };
    r.answer(&call, &Moved { stack: Some(stack), now: StashNow { items: vec![(KIT, 3)], ..StashNow::default() }, ..Moved::default() });
    r.frame();
    let told = r.told();
    assert!(told.contains("\"n\":5") && seen(&told).1 == 3, "{told}");
    assert!(matches!(chest::next(r.now, (1, 4)), Next::Done(c) if c.stack == Some(stack)));
    // Another was first, and too fast is a no as well: never sent again by itself.
    for (n, why) in [(7, "quelqu'un l'a déjà pris"), (8, "trop vite, réessaie")] {
        r.page(n, take(1));
        let (_, call) = chest::send((1, 4), false, None).unwrap();
        r.says(call.number, false, why.into());
        assert!(r.told().contains(why));
        assert_eq!(chest::next(r.now, (1, 4)), Next::Nothing);
        let get = r.call(talk::STASH);
        r.answer(&get, &page(vec![], vec![], false));
        r.frame();
        assert_eq!(seen(&r.told()).1, 0);
        r.now += 5_000;
        r.frames(3);
        assert!(!r.out.iter().any(|c| c.route == talk::STASH_TAKE));
    }
    // Out of the home, it is gone.
    let me = r.g.player.unwrap();
    r.h.go_out(&mut r.g, Some(me));
    assert_eq!(desk().mode(), Mode::None);
}

#[test]
fn a_storage_in_the_world_opens_from_its_circle_for_those_it_is_of() {
    let mut r = Run::new(false);
    let me = r.g.player.unwrap();
    let at = |r: &mut Run, x: f32| {
        r.g.coords.insert(me, [x, 5.0, 10.0]);
        r.now += LOOK_EVERY_MS;
        r.frames(2);
    };
    let building = |owner: Owner, mine: bool| {
        let site = talk::Site {
            chests: vec![[30.0, 5.0, 9.0]],
            flats: vec![talk::Flat { n: 2, chest: Some([35.0, 5.0, 9.0]), ..Default::default() }],
            ..Default::default()
        };
        Home { site: Some(site), flats: vec![talk::Lot { n: 2, home: 9, who: None, mine }], ..home(owner) }
    };
    r.push(&Push::Homes(vec![building(Owner::Other, true)]));
    at(&mut r, 30.0);
    assert_eq!((offer(), r.h.marks[0], r.h.marks.len()), (None, ([35.0, 5.0, 9.0], RING_M), 2), "what everyone shares is not theirs");
    at(&mut r, 35.5);
    assert_eq!(offer().as_deref(), Some("Ouvrir le stockage"));
    r.act();
    let get = r.call(talk::STASH);
    assert_eq!(serde_json::from_str::<StashGet>(&get.body).unwrap(), StashGet { home: Some(9), ..StashGet::START });
    r.answer(&get, &StashPage { home: 9, ..page(vec![(KIT, 5)], vec![], true) });
    assert_eq!(serde_json::from_str::<StashGet>(&r.call(talk::STASH).body).unwrap(), StashGet { item: KIT.into(), weapon: 0, home: Some(9) });
    assert_eq!(desk().mode(), Mode::Stash);
    assert_eq!(offer(), None);
    let told = r.told();
    assert!(told.contains("Loft · Appart 2"), "{told}");
    // What someone else takes is followed there too.
    r.push(&Push::Stash { home: 9, now: StashNow { items: vec![(KIT, 1)], ..StashNow::default() } });
    r.frames(20);
    assert_eq!(seen(&r.told()).1, 1);
    r.page(0, FromPage::Close {});
    r.push(&Push::Homes(vec![building(Owner::Me, false)]));
    at(&mut r, 35.0);
    assert_eq!(offer(), None);
    at(&mut r, 30.0);
    assert_eq!(offer().as_deref(), Some("Ouvrir le stockage"));
}

#[test]
fn one_opens_the_storage_of_a_flat_they_have_or_give_and_sees_it_on_the_map() {
    let flat = |key: bool, owner: Owner| Home { of: 3, key, ..home(owner) };
    for (who, may) in [(flat(true, Owner::Friend), true), (flat(false, Owner::Friend), true), (flat(false, Owner::Other), false)] {
        let mut r = inside(who);
        walk(&mut r, 3.0);
        assert_eq!(offer().is_some(), may);
    }
}
