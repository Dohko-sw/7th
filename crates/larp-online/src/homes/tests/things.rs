//! What lies around Jason and Lucia, laid out by an administrator with the real objects.

use super::arena::click;
use super::*;
use seventh_house::deal::{self, pair, Prop, OBJECTS};
use seventh_house::edit::YardDo;

const BRICK: u16 = 3;

/// From the panel, with one object there already.
fn open() -> Run {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    let [x, y, _] = r.g.coords[&r.g.player.unwrap()];
    r.net.deal.pair = pair([Some([x, y, 9.0, 0.0]), None]);
    r.net.deal.set = Arc::new(vec![Prop { what: 42, at: [x - 3.0, y, 9.0], turn: 0.0 }]);
    r.g.sizes.insert(seventh_house::catalogue::key(OBJECTS[usize::from(BRICK)].model), ([-0.12, -0.09, -0.04], [0.12, 0.09, 0.04]));
    wish(Wish::Things);
    r.frames(2);
    r
}

fn hold(r: &mut Run, what: Option<u16>) {
    r.page(0, FromPage::SiteDo(YardDo::Hold { what }));
}

#[test]
fn what_is_laid_is_seen_at_once_and_kept_when_asked() {
    let mut r = open();
    let me = r.g.player.unwrap();
    let stood = r.g.coords[&me];
    assert!(desk().mode() == Mode::Things && r.g.shot.is_some() && r.h.draws_outside());
    let told = r.told();
    assert!(told.contains("\"push\":\"objects\"") && told.contains("\"placed\":1"), "{told}");
    assert!(r.out.is_empty() && **r.h.things_laid().unwrap() == *r.net.deal.set);
    hold(&mut r, Some(BRICK));
    r.frame();
    click(&mut r, 1.0, 0.0);
    r.frame();
    // Two lie there, and the next one is under the pointer.
    let laid = r.h.things_laid().unwrap().clone();
    assert_eq!(laid.len(), 3);
    assert!((laid[1].at[2] - 9.04).abs() < 0.01, "on its foot: {:?}", laid[1]);
    hold(&mut r, None);
    r.frame();
    assert_eq!(r.h.things_laid().unwrap().len(), 2);
    assert!(r.told().contains("\"dirty\":true"));
    r.page(3, FromPage::ThingsSave {});
    let put = r.call(deal::DRESS);
    let sent: Vec<Prop> = serde_json::from_str(&put.body).unwrap();
    assert_eq!((sent.as_slice(), deal::check(&sent, r.net.deal.pair.unwrap()[0])), (&laid[..2], Ok(())));
    r.says(put.number, false, "Un objet est trop loin d'eux".into());
    assert!(r.told().contains("trop loin") && r.h.things_laid().is_some());
    r.page(4, FromPage::ThingsSave {});
    let put = r.call(deal::DRESS);
    r.says(put.number, true, "{}".into());
    r.frame();
    assert!(r.told().contains("\"dirty\":false"));
    r.page(0, FromPage::SiteLeave {});
    r.frames(3);
    assert!(r.h.things_laid().is_none() && r.g.shot.is_none() && desk().mode() == Mode::None);
    assert!(near(r.h.trip.map_or(stood, |t| [t[0], t[1], t[2]]), stood) < 1.0);
}

#[test]
fn there_is_nothing_to_lay_out_without_them() {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    wish(Wish::Things);
    r.frame();
    assert!(r.h.things_laid().is_none() && desk().mode() == Mode::None);
}
