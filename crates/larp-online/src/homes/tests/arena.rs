//! The maps of the activities, drawn over the world by an administrator.

use super::*;
use seventh_house::edit::{YardDo, YardStep, FOV};

/// The pointer over this place, so many metres from where the drawing began, pressed and let go.
pub(super) fn click(r: &mut Run, x: f64, y: f64) {
    let at = r.h.works.as_ref().unwrap().yard.camera.place([x * 100.0, y * 100.0, 0.0], page::aspect()).unwrap();
    assert!((0.0..1.0).contains(&at.0) && (0.0..1.0).contains(&at.1), "out of the picture: {at:?}");
    for left in [false, true, false] {
        desk().hands.points.push(Point { at, off: false, left, right: false, middle: false });
        r.frame();
    }
}

pub(super) fn step(r: &mut Run, step: YardStep) {
    r.page(0, FromPage::SiteDo(YardDo::Step { step }));
}

/// The list, from the panel, with what the server has.
fn open(all: &[Arena]) -> Run {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    wish(Wish::Arenas);
    r.frame();
    assert_eq!(desk().mode(), Mode::Arenas);
    assert!(!r.told().contains("\"push\":\"arenas\""), "that there are none is not known yet");
    let list = r.call(heist::ARENAS);
    r.answer(&list, &all);
    assert!(r.told().contains("\"push\":\"arenas\""));
    r
}

fn draw(r: &mut Run) {
    for (x, y) in [(-20.0, -10.0), (20.0, -10.0), (20.0, 14.0), (-20.0, 14.0), (-20.0, -10.0)] {
        click(r, x, y);
    }
    step(r, YardStep::Defence);
    click(r, 10.0, 9.0);
    step(r, YardStep::Attack);
    click(r, -14.0, -5.0);
    step(r, YardStep::Loot);
    for (x, y) in [(14.0, 4.0), (6.0, 10.0), (4.0, 2.0)] {
        click(r, x, y);
    }
    step(r, YardStep::Outs);
    for (x, y) in [(-20.0, 8.0), (0.0, -10.0)] {
        click(r, x, y);
    }
}

#[test]
fn a_map_is_drawn_kept_changed_and_deleted() {
    let mut r = open(&[]);
    let me = r.g.player.unwrap();
    let stood = r.g.coords[&me];
    r.page(1, FromPage::ArenaNew {});
    assert!(desk().mode() == Mode::Arena && r.g.shot.is_some() && r.h.draws_outside());
    assert_eq!(r.g.hidden.last(), Some(&(me, true)));
    let told = r.told();
    assert!(told.contains("\"push\":\"drawn\"") && told.contains("\"money\":30000,\"lasts\":60"), "{told}");
    let save = |name: &str| FromPage::ArenaSave { name: name.into(), money: 45_000, lasts: 120 };
    r.page(2, save("Le Dock"));
    assert!(r.out.is_empty() && r.told().contains("manque la zone"));
    draw(&mut r);
    r.page(3, save("  "));
    assert!(r.out.is_empty() && r.told().contains("le nom a de"));
    // The page of a base has nothing to do with it.
    r.page(4, FromPage::HomeSave { id: 0, shell: 7, name: "X".into(), about: String::new(), price: 1, here: false, base: true, tier: None, rent: None, sale: None, block: None });
    assert!(r.out.is_empty());
    // Far away the body follows the camera.
    desk().hands.held = vec![b'Z'];
    r.frames(400);
    desk().hands.held.clear();
    assert!(near(r.g.coords[&me], stood) > 20.0);
    r.told();

    r.page(5, save(" Le Dock "));
    let put = r.call(heist::ARENA_PUT);
    let mut a: Arena = serde_json::from_str(&put.body).unwrap();
    assert_eq!((a.id, a.name.as_str(), a.money, a.lasts, a.zone.len(), a.loot.len(), a.outs.len()), (0, "Le Dock", 45_000, 120, 4, 3, 2));
    assert_eq!(a.check(), Ok(()));
    assert!(near(a.loot[0], [stood[0] + 14.0, stood[1] + 4.0, 9.0]) < 0.2, "{:?}", a.loot);
    // Refused by the server: the drawing goes on.
    r.says(put.number, false, "il y a déjà trop de maps".into());
    assert!(r.told().contains("trop de maps") && desk().mode() == Mode::Arena && r.h.works.is_some());
    r.page(6, save("Le Dock"));
    let put = r.call(heist::ARENA_PUT);
    a.id = 5;
    r.answer(&put, &[&a]);
    assert!(r.told().contains("\"loot\":3,\"outs\":2"));
    r.frame();
    assert_eq!((desk().mode(), r.g.shot.is_none()), (Mode::Arenas, true));
    assert!(desk().overlay.is_none());
    assert_eq!((xyz(r.h.trip.take().unwrap()), r.g.hidden.last()), (stood, Some(&(me, false))));

    // Changed: one place of the money less.
    r.page(7, FromPage::ArenaOpen { id: 9 });
    assert!(r.told().contains("n'existe plus") && r.h.works.is_none());
    r.page(8, FromPage::ArenaOpen { id: 5 });
    assert!(desk().mode() == Mode::Arena && r.told().contains("\"dirty\":false"));
    step(&mut r, YardStep::Loot);
    r.page(0, FromPage::SiteDo(YardDo::Delete));
    r.page(9, save("Le Dock"));
    let put = r.call(heist::ARENA_PUT);
    let b: Arena = serde_json::from_str(&put.body).unwrap();
    assert_eq!((b.id, b.loot.len(), b.outs.len()), (5, 2, 2));
    assert!((0..4).all(|i| near(a.zone[i], b.zone[i]) < 0.01));
    r.answer(&put, &[&b]);
    r.frames(2);

    r.page(10, FromPage::ArenaDelete { id: 5 });
    let drop = r.call(heist::ARENA_DROP);
    assert_eq!(serde_json::from_str::<Id>(&drop.body).unwrap(), Id { id: 5 });
    r.told();
    r.answer(&drop, &Vec::<Arena>::new());
    assert!(r.told().contains("\"arenas\":[]") && desk().mode() == Mode::Arenas);
}

#[test]
fn drawing_a_map_is_left_and_ends_with_the_right_to() {
    let mut r = open(&[]);
    r.page(1, FromPage::ArenaNew {});
    r.page(0, FromPage::SiteLeave {});
    r.frames(2);
    assert!(r.h.works.is_none() && desk().mode() == Mode::None && r.h.trip.take().is_some());
    r.page(2, FromPage::ArenaNew {});
    assert!(r.h.works.is_some());
    r.push(&Push::Admin(false));
    r.frames(2);
    assert!(r.h.works.is_none() && desk().mode() == Mode::None && r.h.trip.is_some());
    // The list too.
    let mut r = {
        drop(r);
        open(&[])
    };
    r.push(&Push::Admin(false));
    assert_eq!(desk().mode(), Mode::None);
}

#[test]
fn the_largest_map_fits_a_call() {
    let far = |i: usize| [-4_321.123_4 - i as f32 * 1.234_5, -3_210.987_6 + i as f32 * 1.234_5, 123.456_78];
    let start = [-4_321.123_4, -3_210.987_6, 123.456_78, -1.234_567_8];
    let a = Arena {
        id: i64::MAX,
        name: "é".repeat(talk::MOST_NAME),
        zone: (0..*talk::CORNERS.end()).map(far).collect(),
        attack: start,
        defence: start,
        more: vec![start; *heist::STARTS.end() - 2],
        points: (0..*heist::POINTS.end()).map(far).collect(),
        loot: (0..*heist::LOOTS.end()).map(far).collect(),
        outs: (0..*heist::OUTS.end()).map(far).collect(),
        money: *heist::MONEY.end(),
        lasts: *heist::LASTS.end(),
    };
    let long = calls::json(&a).len();
    assert!(long <= seventh_proto::phone::MOST_CALL, "{long}");
}

/// What is drawn over the world, as a picture.
pub(super) fn picture(r: &mut Run, name: &str) {
    r.frames(2);
    let pose = r.h.works.as_ref().unwrap().yard.pose();
    let (sp, cp) = pose.pitch.to_radians().sin_cos();
    let (sy, cy) = pose.yaw.to_radians().sin_cos();
    let [x, y, z] = pose.at;
    let matrix = [[cy, sy, 0.0, 0.0], [sy * sp, -cy * sp, cp, 0.0], [sy * cp, -cy * cp, -sp, 0.0], [x, y, z, 1.0]];
    let cam = crate::ui::CameraPose { matrix, fov_degrees: FOV, aspect: page::aspect() };
    crate::ui::tests::shots(name, |p| draw::paint(p, Some(&cam)));
}

/// With `LARP_MENU_SHOTS`.
#[test]
fn as_pictures() {
    let mut r = open(&[]);
    r.page(1, FromPage::ArenaNew {});
    draw(&mut r);
    for (name, on) in [("attack", YardStep::Attack), ("loot", YardStep::Loot), ("outs", YardStep::Outs)] {
        step(&mut r, on);
        picture(&mut r, &format!("map-{name}"));
    }
}
