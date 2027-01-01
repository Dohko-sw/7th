//! The drop points of the deliveries, in an administrator's list.

use super::*;
use seventh_house::haul::{self, Drop};

fn open(all: &[Drop]) -> Run {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    wish(Wish::Arenas);
    r.frame();
    let maps = r.call(heist::ARENAS);
    r.answer(&maps, &Vec::<Arena>::new());
    r.page(1, FromPage::Drops {});
    assert_eq!(desk().mode(), Mode::Drops);
    let list = r.call(haul::DROPS);
    r.answer(&list, &all);
    r
}

#[test]
fn a_drop_point_is_added_moved_and_taken_away() {
    let here = {
        let r = Run::new(true);
        r.g.coords[&r.g.player.unwrap()]
    };
    let at = |x: f32| [here[0] + x, here[1], here[2]];
    let mut r = open(&[Drop { id: 1, at: at(3_000.0) }, Drop { id: 2, at: at(40.0) }]);
    let told = r.told();
    let (near_one, far_one) = (told.find("\"far\":40").unwrap(), told.find("\"far\":3000").unwrap());
    assert!(near_one < far_one, "{told}");

    r.page(2, FromPage::DropPut { id: None });
    let put = r.call(haul::DROP_PUT);
    let p: Drop = serde_json::from_str(&put.body).unwrap();
    assert!(p.id == 0 && near(p.at, here) < 2.0);
    r.answer(&put, &[p]);
    assert!(r.told().contains("\"far\":0"));
    r.page(3, FromPage::DropPut { id: Some(2) });
    let put = r.call(haul::DROP_PUT);
    assert_eq!(serde_json::from_str::<Drop>(&put.body).unwrap().id, 2);
    r.says(put.number, false, "act: il y a déjà trop de points".into());
    assert!(r.told().contains("trop de points") && desk().mode() == Mode::Drops);
    r.page(4, FromPage::DropDelete { id: 2 });
    let drop = r.call(haul::DROP_DEL);
    assert_eq!(serde_json::from_str::<Id>(&drop.body).unwrap(), Id { id: 2 });
    r.answer(&drop, &Vec::<Drop>::new());
    assert!(r.told().contains("\"drops\":[]"));
    r.push(&Push::Admin(false));
    assert_eq!(desk().mode(), Mode::None);
}
