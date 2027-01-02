//! The drop points of the deliveries, all placed by an administrator in one view.

use super::arena::{click, picture};
use super::*;
use seventh_house::edit::YardDo;
use seventh_house::haul::{self, Drop, MOST_DROPS};

/// From the panel, with what the server has.
fn open(all: &[Drop]) -> Run {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    r.g.far = Some(30.0);
    wish(Wish::Drops);
    r.frame();
    assert_eq!(desk().mode(), Mode::None);
    let list = r.call(haul::DROPS);
    r.answer(&list, &all);
    assert!(desk().mode() == Mode::Drops && r.g.shot.is_some() && r.h.draws_outside());
    r
}

fn wait(r: &mut Run, ms: u64) {
    r.frame();
    r.now += ms;
    r.frame();
}

fn sent(r: &mut Run) -> (Call, Vec<Drop>) {
    let call = r.call(haul::DROPS_PUT);
    let all = serde_json::from_str(&call.body).unwrap();
    (call, all)
}

fn look(r: &Run) -> [f32; 3] {
    r.h.works.as_ref().unwrap().yard.looked_at()
}

#[test]
fn the_points_are_placed_one_after_the_other_and_kept_by_themselves() {
    let mut r = open(&[]);
    let me = r.g.player.unwrap();
    let stood = r.g.coords[&me];
    assert!(r.told().contains("\"push\":\"placed\""));
    click(&mut r, 0.0, 8.0);
    assert!(r.out.is_empty(), "not at each click");
    wait(&mut r, 2_000);
    let (call, all) = sent(&mut r);
    assert!(all.len() == 1 && (all[0].at[2] - 9.0).abs() < 0.1, "{all:?}");
    assert!(r.told().contains("\"saved\":false"));
    r.answer(&call, &all);
    r.frame();
    assert!(r.told().contains("\"saved\":true"));
    wait(&mut r, 20_000);
    assert!(r.out.is_empty(), "nothing changed");

    // At the other end of the map without leaving the view: the body goes there, for it to load.
    r.page(0, FromPage::DropsGo { x: stood[0] + 4_000.0, y: stood[1] - 2_500.0 });
    wait(&mut r, 1_000);
    r.frames(60);
    assert!(near(r.g.coords[&me], stood) > 4_000.0);
    assert!((look(&r)[2] - 9.0).abs() < 1.0, "on the ground that came: {:?}", look(&r));
    click(&mut r, 4_000.0, -2_500.0);
    // Near the last one: it does not stay, and the page is told so.
    click(&mut r, 4_010.0, -2_500.0);
    r.frame();
    let told = r.told();
    assert!(told.contains("\"turned_away\":1"), "{told}");
    picture(&mut r, "drops");

    // What the page asks before it leaves is answered once the server has it.
    // One that is on its way is waited for: sent again after the next, it would undo it.
    wait(&mut r, 2_000);
    let (first, _) = sent(&mut r);
    r.page(0, FromPage::DropsGo { x: stood[0] - 1_000.0, y: stood[1] });
    wait(&mut r, 1_000);
    r.frames(60);
    click(&mut r, -1_000.0, 0.0);
    r.page(4, FromPage::DropsSave {});
    r.frame();
    assert!(r.out.is_empty());
    r.says(first.number, false, "trop vite, réessaie".into());
    wait(&mut r, 3_000);
    let (again, two) = sent(&mut r);
    r.answer(&again, &two);
    r.frame();
    let (call, all) = sent(&mut r);
    assert_eq!((two.len(), all.len(), haul::check_drops(&all)), (2, 3, Ok(())));
    assert!(!r.told().contains("\"n\":4"));
    r.answer(&call, &all);
    r.frame();
    assert!(r.told().contains("\"n\":4,\"answer\":null"));
    r.page(5, FromPage::DropsSave {});
    r.frame();
    assert!(r.out.is_empty() && r.told().contains("\"n\":5,\"answer\":null"));
    r.page(0, FromPage::SiteLeave {});
    r.frame();
    assert!(r.h.works.is_none() && desk().mode() == Mode::None && r.g.shot.is_none());
    assert_eq!(xyz(r.h.trip.take().unwrap()), stood);
}

#[test]
fn those_there_are_can_be_gone_to_moved_and_removed() {
    let known: Vec<Drop> = (0..3).map(|i| Drop { id: i + 1, at: [900.0 * i as f32, 50.0, 9.0] }).collect();
    let mut r = open(&known);
    assert!(r.told().contains("\"saved\":true"));
    desk().hands.keys.push((b'B', Default::default()));
    r.frame();
    assert!((look(&r)[0] - 1_800.0).abs() < 1.0 && r.told().contains("\"chosen\":3"));
    r.page(0, FromPage::SiteDo(YardDo::See { n: 2 }));
    r.page(0, FromPage::SiteDo(YardDo::Delete));
    wait(&mut r, 2_000);
    let (call, all) = sent(&mut r);
    assert_eq!(all.iter().map(|d| d.at[0].round()).collect::<Vec<_>>(), [0.0, 1_800.0]);
    // Refused: said once, and sent again a while after.
    r.says(call.number, false, "réessaie plus tard".into());
    wait(&mut r, 2_000);
    let told = r.told();
    assert!(r.out.is_empty() && told.contains("\"saved\":false"), "{:?} {told}", r.out);
    wait(&mut r, 6_000);
    let (call, again) = sent(&mut r);
    assert_eq!(again, all);
    r.answer(&call, &all);
    r.page(0, FromPage::SiteDo(YardDo::Undo));
    wait(&mut r, 2_000);
    assert_eq!(sent(&mut r).1.len(), 3);
}

#[test]
fn the_shore_of_the_map_is_told_once_it_is_read() {
    let mut r = open(&[]);
    let mut told = r.told();
    r.until("the shore", |r| {
        told += &r.told();
        told.contains("\"push\":\"chart\"")
    });
    // The page came back: all of it again.
    r.page(0, FromPage::Ready {});
    let told = r.told();
    assert!(told.contains("\"push\":\"chart\"") && told.contains("\"mode\":\"drops\""));
}

#[test]
fn the_points_are_an_administrators() {
    let mut r = open(&[]);
    r.push(&Push::Admin(false));
    r.frames(2);
    assert!(r.h.works.is_none() && desk().mode() == Mode::None);
    // Nor do they open over something else being drawn, when the answer comes late.
    drop(r);
    let mut r = open(&[]);
    wish(Wish::Drops);
    r.page(7, FromPage::Drops {});
    let late = r.call(haul::DROPS);
    r.answer(&late, &Vec::<Drop>::new());
    assert!(r.told().contains("\"n\":7,\"error\""));
}

#[test]
fn all_the_points_fit_a_call() {
    let all: Vec<Drop> = (0..MOST_DROPS).map(|i| Drop { id: 0, at: [-4_321.12 - 400.0 * i as f32, -3_210.98, 123.45] }).collect();
    let long = calls::json(&all).len();
    assert!(long <= seventh_proto::phone::MOST_CALL, "{long}");
}
