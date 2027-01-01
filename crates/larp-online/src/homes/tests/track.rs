//! The tracks of the races, drawn over the world by an administrator.

use super::arena::{click, picture, step};
use super::*;
use seventh_house::edit::{YardDo, YardStep};
use seventh_house::race::{Gate, GATES, LAPS, PRIZE};

fn open(all: &[Track]) -> Run {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    wish(Wish::Arenas);
    r.frame();
    let maps = r.call(heist::ARENAS);
    r.answer(&maps, &Vec::<Arena>::new());
    r.page(1, FromPage::Tracks {});
    assert_eq!(desk().mode(), Mode::Tracks);
    let list = r.call(race::TRACKS);
    r.answer(&list, &all);
    assert!(r.told().contains("\"push\":\"tracks\""));
    r
}

fn save(name: &str) -> FromPage {
    FromPage::TrackSave { name: name.into(), laps: 4, prize: 12_000 }
}

#[test]
fn a_track_is_drawn_kept_changed_and_deleted() {
    let mut r = open(&[]);
    let me = r.g.player.unwrap();
    let stood = r.g.coords[&me];
    r.page(2, FromPage::TrackNew {});
    assert!(desk().mode() == Mode::Track && r.g.shot.is_some() && r.h.draws_outside());
    let told = r.told();
    assert!(told.contains("\"push\":\"traced\"") && told.contains("\"laps\":3,\"prize\":10000") && told.contains("\"step\":\"start\""), "{told}");
    r.page(3, save("La boucle"));
    assert!(r.out.is_empty() && r.told().contains("manque le départ"));
    click(&mut r, 0.0, -8.0);
    step(&mut r, YardStep::Gates);
    click(&mut r, 0.0, 12.0);
    // Away with the camera: the next ones are far, the body goes there too.
    desk().hands.held = vec![b'Z'];
    r.frames(400);
    desk().hands.held.clear();
    r.frames(60);
    assert!(near(r.g.coords[&me], stood) > 100.0);
    let eye = r.h.works.as_ref().unwrap().yard.looked_at();
    click(&mut r, f64::from(eye[0] - stood[0]), f64::from(eye[1] - stood[1]));
    picture(&mut r, "track");
    r.page(4, save("  "));
    assert!(r.out.is_empty() && r.told().contains("le nom a de"));
    // Nor is it a map, whatever a page says.
    r.page(5, FromPage::ArenaSave { name: "X".into(), money: 45_000, lasts: 120 });
    assert!(r.out.is_empty());
    r.page(6, save(" La boucle "));
    let put = r.call(race::TRACK_PUT);
    let mut t: Track = serde_json::from_str(&put.body).unwrap();
    assert_eq!((t.id, t.name.as_str(), t.laps, t.prize, t.closed, t.gates.len()), (0, "La boucle", 4, 12_000, true, 2));
    assert_eq!(t.check(), Ok(()));
    r.says(put.number, false, "il y a déjà trop de circuits".into());
    assert!(r.told().contains("trop de circuits") && desk().mode() == Mode::Track);
    r.page(7, save("La boucle"));
    let put = r.call(race::TRACK_PUT);
    t.id = 5;
    r.answer(&put, &[&t]);
    r.frame();
    assert_eq!((desk().mode(), r.g.shot.is_none()), (Mode::Tracks, true));
    assert_eq!(xyz(r.h.trip.take().unwrap()), stood);

    r.page(8, FromPage::TrackOpen { id: 9 });
    assert!(r.told().contains("n'existe plus") && r.h.works.is_none());
    r.page(9, FromPage::TrackOpen { id: 5 });
    assert!(desk().mode() == Mode::Track && r.told().contains("\"dirty\":false"));
    r.page(0, FromPage::SiteDo(YardDo::Round { on: false }));
    r.page(10, save("La boucle"));
    let put = r.call(race::TRACK_PUT);
    let b: Track = serde_json::from_str(&put.body).unwrap();
    assert!((b.id, b.closed, b.gates.len()) == (5, false, 2) && near(b.gates[1].at, t.gates[1].at) < 0.05);
    r.answer(&put, &[&b]);
    r.frames(2);
    r.page(11, FromPage::TrackDelete { id: 5 });
    let drop = r.call(race::TRACK_DROP);
    assert_eq!(serde_json::from_str::<Id>(&drop.body).unwrap(), Id { id: 5 });
    r.told();
    r.answer(&drop, &Vec::<Track>::new());
    assert!(r.told().contains("\"tracks\":[]") && desk().mode() == Mode::Tracks);
}

#[test]
fn the_tracks_are_an_administrators() {
    let mut r = open(&[]);
    r.page(2, FromPage::TrackNew {});
    assert!(r.h.works.is_some());
    r.push(&Push::Admin(false));
    r.frames(2);
    assert!(r.h.works.is_none() && desk().mode() == Mode::None);
    drop(r);
    let mut r = open(&[]);
    r.push(&Push::Admin(false));
    assert_eq!(desk().mode(), Mode::None);
}

#[test]
fn the_longest_track_fits_a_call() {
    let gate = |i: usize| Gate { at: [-4_321.12 - i as f32 * 1.23, -3_210.98 + i as f32 * 1.27, 123.45], turn: -1.234, wide: 16.55 };
    let t = Track {
        id: i64::MAX,
        name: "é".repeat(talk::MOST_NAME),
        start: [-4_321.123_4, -3_210.987_6, 123.456_78, -1.234_567_8],
        gates: (0..*GATES.end()).map(gate).collect(),
        closed: true,
        laps: *LAPS.end(),
        prize: *PRIZE.end(),
    };
    let long = calls::json(&t).len();
    assert!(long <= seventh_proto::phone::MOST_CALL, "{long}");
}
