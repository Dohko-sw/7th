//! The list of all that is placed, and the card of each.

use super::*;
use seventh_house::manage::{self as m, Change, Kind, Place, Places};

/// The list, from the panel, on a server that knows nothing of it.
pub(super) fn open_old(r: &mut Run) {
    wish(Wish::Bases);
    r.frame();
    let all = r.call(m::ALL);
    r.says(all.number, false, "route inconnue".into());
}

fn place(id: i64) -> Place {
    Place { id, kind: Kind::Home, name: format!("N{id}"), price: 5, shell: 7, inside: "Dock".into(), door: [30.0, 40.0, 9.0, 1.0], photo: 2, ..Place::default() }
}

/// The list with these, on a server of today.
fn open(all: Vec<Place>) -> Run {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    wish(Wish::Bases);
    r.frame();
    assert!(desk().mode() == Mode::Bases && r.told().contains("\"places\":null"));
    let shells = r.call(talk::SHELLS);
    r.answer(&shells, &vec![ShellCard { id: 7, name: "Dock".into(), rev: 1, homes: 1 }]);
    let call = r.call(m::ALL);
    r.answer(&call, &Places { all, next: None });
    r
}

#[test]
fn the_whole_list_comes_in_pages_and_again_when_it_changed() {
    let mut r = Run::new(true);
    let me = r.g.player.unwrap();
    let at = r.g.coords[&me];
    wish(Wish::Bases);
    r.frame();
    let first = r.call(m::ALL);
    assert_eq!(first.body, r#"{"after":0}"#);
    r.answer(&first, &Places { all: vec![place(1), place(2)], next: Some(2) });
    let second = r.call(m::ALL);
    assert_eq!(second.body, r#"{"after":2}"#);
    assert!(!r.told().contains("\"id\":1"), "all at once");
    let lived = Place { who: Some("Bob".into()), rented: true, door: [at[0] + 30.0, at[1] + 40.0, at[2], 0.0], ..place(5) };
    r.answer(&second, &Places { all: vec![lived], next: None });
    let told = r.told();
    assert!(told.contains("\"old\":false") && told.contains("\"who\":\"Bob\"") && told.contains("\"far\":50"), "{told}");
    // Several changes are asked for once, and only while it is looked at.
    for _ in 0..3 {
        r.push(&Push::Places {});
    }
    assert!(r.out.iter().all(|c| c.route != m::ALL));
    r.frames(120);
    let again = r.call(m::ALL);
    assert!(r.out.iter().all(|c| c.route != m::ALL));
    r.answer(&again, &Places { all: vec![place(1)], next: None });
    r.page(0, FromPage::Close {});
    r.push(&Push::Places {});
    r.frames(200);
    assert!(r.out.iter().all(|c| c.route != m::ALL));
    // A server that says the same page for ever is not asked for ever.
    wish(Wish::Bases);
    r.frame();
    for _ in 0..2 {
        let call = r.call(m::ALL);
        r.answer(&call, &Places { all: vec![place(4)], next: Some(4) });
    }
    assert!(r.out.iter().all(|c| c.route != m::ALL));
}

#[test]
fn an_older_server_lists_what_every_game_knows() {
    let mut r = Run::new(true);
    r.push(&Push::Homes(vec![home(Owner::Other), Home { id: 5, ..base() }]));
    open_old(&mut r);
    let told = r.told();
    assert!(told.contains("\"old\":true") && told.contains("\"who\":\"Quelqu'un\"") && told.contains("\"kind\":\"base\""), "{told}");
    // Another refusal is only said, and leaves what was listed.
    r.h.listed.changed(r.now);
    r.frames(120);
    let call = r.call(m::ALL);
    r.says(call.number, false, "réservé aux administrateurs".into());
    assert!(r.told().contains("réservé aux administrateurs"));
}

#[test]
fn a_card_is_saved_with_one_button() {
    let mut r = open(vec![place(4)]);
    let change = Change { id: 4, name: Some("Le Cap".into()), price: Some(9), ..Change::default() };
    r.page(3, FromPage::PlaceSave { change: change.clone(), ready: None, photo: false });
    let call = r.call(m::CHANGE);
    assert_eq!(serde_json::from_str::<Change>(&call.body).unwrap(), change);
    r.says(call.number, false, "prix : trop".into());
    assert!(r.told().contains("prix : trop") && desk().mode() == Mode::Bases);
    r.page(4, FromPage::PlaceSave { change, ready: None, photo: false });
    let call = r.call(m::CHANGE);
    r.answer(&call, &Id { id: 4 });
    assert!(r.told().contains("{\"n\":4,\"answer\":null}"));
    r.frames(2);
    r.call(m::ALL);
    // One that is there at once is kept under its name first, once.
    let model = seventh_house::ready::MODELS[0];
    let furnish = || FromPage::PlaceSave { change: Change { id: 4, ..Change::default() }, ready: Some(model.key.into()), photo: false };
    r.page(5, furnish());
    let kept = loop {
        let put = r.call(talk::PUT);
        let p: Put = serde_json::from_str(&put.body).unwrap();
        assert_eq!(p.what, What::Shell { id: 0, name: model.name.into() });
        let at = p.at + base64::decode(&p.data).unwrap().len();
        r.answer(&put, &Stored { at, id: (at == p.of).then_some(12) });
        if at == p.of {
            break r.call(m::CHANGE);
        }
    };
    assert_eq!(kept.body, r#"{"id":4,"shell":12}"#);
    r.answer(&kept, &Id { id: 4 });
    let shells = r.call(talk::SHELLS);
    r.answer(&shells, &vec![ShellCard { id: 12, name: model.name.into(), rev: 1, homes: 1 }]);
    r.page(6, furnish());
    assert_eq!(r.call(m::CHANGE).body, r#"{"id":4,"shell":12}"#);
    assert!(r.out.iter().all(|c| c.route != talk::PUT));
    r.page(7, FromPage::PlaceSave { change: Change { id: 4, ..Change::default() }, ready: Some("?".into()), photo: false });
    assert!(r.told().contains("{\"n\":7,\"error\""));
}

#[test]
fn a_photo_goes_with_the_card_or_not_at_all() {
    let mut r = open(vec![place(4)]);
    let only = |photo| FromPage::PlaceSave { change: Change { id: 4, ..Change::default() }, ready: None, photo };
    r.page(1, FromPage::PlacePhoto { id: 4 });
    assert!(r.h.shoot.is_some() && r.h.listed.framed() == 4);
    r.h.shoot = None;
    desk().set_aside(false);
    r.h.listed.taken(vec![1, 2, 3]);
    assert!(r.out.iter().all(|c| c.route != talk::PUT));
    r.page(2, only(true));
    let put: Put = serde_json::from_str(&r.call(talk::PUT).body).unwrap();
    assert_eq!((put.what, put.of), (What::Photo { home: 4 }, 3));
    assert!(r.out.iter().all(|c| c.route != m::CHANGE), "nothing else was changed");
    // Taken, but the card was left since.
    r.page(3, FromPage::PlacePhoto { id: 4 });
    r.h.shoot = None;
    desk().set_aside(false);
    r.h.listed.taken(vec![1, 2, 3]);
    r.page(4, only(false));
    assert!(r.out.iter().all(|c| c.route != talk::PUT) && r.h.listed.framed() == 0);
}

#[test]
fn the_photos_one_looks_at_come_two_at_a_time() {
    let mut r = open((1..=6).map(|id| Place { photo: i64::from(id != 2), ..place(id) }).collect());
    r.page(0, FromPage::PlacePhotos { ids: vec![1, 2, 3, 4] });
    r.frame();
    let all: Vec<Call> = [r.call(m::PHOTO), r.call(m::PHOTO)].into();
    let ids: Vec<i64> = all.iter().map(|c| serde_json::from_str::<Get>(&c.body).unwrap().id).collect();
    assert!(ids == [1, 3] && r.out.iter().all(|c| c.route != m::PHOTO), "the second has none");
    r.answer(&all[0], &Piece { at: 0, of: 3, data: base64::encode(&[1, 2, 3]), rev: 1 });
    r.frames(2);
    assert!(r.told().contains("\"push\":\"photo\",\"home\":1"));
    r.call(m::PHOTO);
    // Seen again: the one it has.
    r.page(0, FromPage::PlacePhotos { ids: vec![1] });
    r.answer(&all[1], &Piece { at: 0, of: 3, data: base64::encode(&[1, 2, 3]), rev: 1 });
    r.frames(2);
    assert!(r.told().contains("\"home\":1") && r.out.iter().all(|c| c.route != m::PHOTO));
}

#[test]
fn one_goes_to_its_door_looks_in_it_and_deletes_it() {
    let mut r = open(vec![place(4)]);
    r.page(1, FromPage::PlaceRoom { id: -1 });
    let room = r.call(m::ROOM);
    r.answer(&room, &m::Room { stores: 2, ..Default::default() });
    assert!(r.told().contains("\"stores\":2"));
    r.page(2, FromPage::PlaceSee { id: 4, shell: Some(-1) });
    assert_eq!(r.call(m::SEE).body, r#"{"home":4,"shell":-1}"#);
    r.page(3, FromPage::HomeDelete { id: 4 });
    let call = r.call(talk::HOME_DELETE);
    r.answer(&call, &());
    assert_eq!(desk().mode(), Mode::Bases, "the list stays");
    // Not from a vehicle.
    let me = r.g.player.unwrap();
    r.g.seated.insert(me, ([9, 0], -1));
    r.page(4, FromPage::PlaceGo { id: 4 });
    assert!(r.h.trip.is_none() && r.told().contains("descends d'abord"));
    r.g.seated.remove(&me);
    r.page(5, FromPage::PlaceGo { id: 99 });
    assert!(r.h.trip.is_none());
    r.page(6, FromPage::PlaceGo { id: 4 });
    assert_eq!((r.h.trip.take(), desk().mode()), (Some([30.0, 40.0, 9.0 + BODY_M, 1.0]), Mode::None));
}
