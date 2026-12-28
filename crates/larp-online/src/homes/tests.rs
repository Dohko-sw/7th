use super::*;
use crate::house::scene::tests::fake;
use crate::net::ConnState;
use crate::remotes::fake::FakeGame;
use seventh_house::catalogue;
use seventh_house::talk::{Get, Piece, Put, Stored};
use seventh_proto::phone::Says;
use std::sync::{Mutex, MutexGuard};

/// The desk is one for the whole program, and so is the picture without anything of ours.
pub(super) static ONE: Mutex<()> = Mutex::new(());

struct Run {
    g: FakeGame,
    h: Homes,
    net: Shared,
    now: u64,
    out: Vec<Call>,
    _one: MutexGuard<'static, ()>,
}

impl Run {
    /// In the world, the page there, an administrator or not.
    fn new(admin: bool) -> Run {
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        *desk() = Desk::new();
        desk().ready = true;
        let mut net = Shared::new("Ana");
        net.state = ConnState::Welcomed { id: 1 };
        let h = Homes { scene: Some(fake().0), ..Homes::default() };
        let mut r = Run { g: FakeGame::in_world(), h, net, now: 1_000, out: Vec::new(), _one: one };
        r.frame();
        let hello = r.call(talk::HELLO);
        r.answer(&hello, &Hello { admin });
        r
    }

    fn frame(&mut self) {
        self.now += 16;
        let ped = self.g.player.unwrap();
        self.h.hear(&mut self.g, self.now, &self.net);
        let mut out = Vec::new();
        self.h.frame(&mut self.g, self.now, ped, &self.net, true, &mut out);
        self.out.extend(out.into_iter().filter_map(|o| if let Outgoing::Home(c) = o { Some(c) } else { None }));
    }

    fn frames(&mut self, n: usize) {
        (0..n).for_each(|_| self.frame());
    }

    fn until(&mut self, what: &str, mut is: impl FnMut(&mut Run) -> bool) {
        let start = std::time::Instant::now();
        while !is(self) {
            self.frame();
            assert!(start.elapsed().as_secs() < 60, "{what}: {:?}", self.h.step);
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
    }

    /// The one call of this route that was sent.
    fn call(&mut self, route: &str) -> Call {
        let at = self.out.iter().position(|c| c.route == route);
        self.out.remove(at.unwrap_or_else(|| panic!("no {route} in {:?}", self.out)))
    }

    fn says(&mut self, number: u32, ok: bool, body: String) {
        let seq = self.net.homes.back().map_or(0, |s| s.0) + 1;
        self.net.homes.push_back((seq, Says { number, ok, body }));
        self.frame();
    }

    fn answer(&mut self, call: &Call, with: &impl serde::Serialize) {
        self.says(call.number, true, calls::json(with));
    }

    fn push(&mut self, push: &Push) {
        self.says(0, true, calls::json(push));
    }

    fn page(&mut self, n: u32, what: FromPage) {
        desk().hear(&serde_json::to_string(&Said { n, what }).unwrap(), &mut 0);
        self.frame();
    }

    /// The key that uses things, pressed.
    fn act(&mut self) {
        for held in [false, true, false] {
            let _ = desk().act(held, b'E', true);
        }
        self.frame();
    }

    fn told(&mut self) -> String {
        desk().take_out().into_iter().filter_map(|t| if let larp_phone::Tell::Say(s) = t { Some(s) } else { None }).collect()
    }
}

fn home(owner: Owner) -> Home {
    Home { id: 4, shell: 7, door: [1.0, 0.0, 9.0, 0.5], name: "Loft".into(), about: "Calme.".into(), price: 5_000, owner, photo: 0, key: false, keys: vec![] }
}

#[test]
fn one_looks_at_a_home_visits_it_and_comes_back_out() {
    let mut r = Run::new(false);
    r.push(&Push::Homes(vec![home(Owner::Free)]));
    r.frames(2);
    assert_eq!(desk().offer.as_deref(), Some("Loft, à vendre"));
    r.act();
    assert_eq!(desk().mode(), Mode::Card);
    assert!(r.told().contains("\"push\":\"card\""));
    r.page(3, FromPage::HomeVisit { id: 4 });
    let visit = r.call(talk::VISIT);
    r.answer(&visit, &());
    assert!(!r.h.takes([VOID[0], VOID[1], VOID[2], 0.0], r.now), "not told why yet");
    r.push(&Push::Inside { home: 4, shell: 7, rev: 2, as_: As::Visitor });
    assert!(desk().mode() == Mode::None && desk().busy.is_some());
    assert!(r.h.takes([VOID[0], VOID[1], VOID[2], 0.0], r.now) && !r.h.away());
    let get = r.call(talk::SHELL_GET);
    assert_eq!(serde_json::from_str::<Get>(&get.body).unwrap(), Get { id: 7, at: 0 });
    let plan = Plan::default();
    let data = plan.write();
    r.answer(&get, &Piece { at: 0, of: data.len(), data: base64::encode(&data), rev: 2 });
    r.until("inside", |r| r.h.step == Step::In);
    let me = r.g.player.unwrap();
    let (floor, _) = scene::entry(&plan, VOID);
    assert!(near(r.g.coords[&me], floor) < 1.1 && r.h.away());
    r.frames(2);
    assert_eq!(desk().offer.as_deref(), Some("Sortir"));

    // Upstairs, as high as a home goes, one has not fallen, and there is no way out.
    let (stood, top) = (r.g.coords[&me], VOID[2] + 3.0 * 6.25 + BODY_M);
    r.g.coords.get_mut(&me).unwrap()[2] = top;
    r.frames(3);
    assert!(r.h.step == Step::In && r.g.coords[&me][2] == top && desk().offer.is_none());
    r.g.coords.insert(me, stood);
    r.frames(2);

    // The floor gives way once: back on it.
    r.g.coords.get_mut(&me).unwrap()[2] -= 30.0;
    r.frames(1);
    assert!(matches!(r.h.step, Step::Entering { .. }));
    r.until("inside again", |r| r.h.step == Step::In);

    r.frames(2);
    r.act();
    r.frame();
    let leave = r.call(talk::LEAVE);
    r.answer(&leave, &());
    r.push(&Push::Outside { at: home(Owner::Free).door });
    assert!(!r.h.takes(home(Owner::Free).door, r.now));
    assert_eq!(r.h.outside(home(Owner::Free).door)[2], 10.0, "the door is at the ground, a body's middle is not");
    r.h.go_out(&mut r.g, Some(me));
    r.frames(300);
    assert!(!r.h.away() && r.g.existing.len() == 1, "nothing left but the player");
}

#[test]
fn a_door_that_is_not_ones_own_is_rung_at_and_who_rings_is_answered() {
    let mut r = Run::new(false);
    r.push(&Push::Homes(vec![home(Owner::Other)]));
    r.frames(2);
    r.act();
    r.page(3, FromPage::HomeRing { id: 4 });
    let ring = r.call(talk::RING);
    r.says(ring.number, false, "personne ne répond".into());
    assert_eq!(desk().mode(), Mode::Card, "the card says why");
    r.page(4, FromPage::HomeRing { id: 4 });
    let ring = r.call(talk::RING);
    r.answer(&ring, &());
    assert_eq!(desk().mode(), Mode::None);
    // The other side of the door.
    let press = |r: &mut Run, key: &[u8]| {
        desk().at_bell(&[], true);
        desk().at_bell(key, true);
        r.frame();
    };
    r.push(&Push::Rings { who: 7, name: "Zoé".into() });
    r.push(&Push::Rings { who: 8, name: "Lou".into() });
    assert_eq!(desk().bell.as_deref(), Some("Zoé"));
    press(&mut r, b"O");
    let said = |c: Call| serde_json::from_str::<talk::Answer>(&c.body).unwrap();
    let call = r.call(talk::ANSWER);
    assert_eq!(said(call), talk::Answer { who: 7, open: true });
    assert_eq!(desk().bell.as_deref(), Some("Lou"));
    r.push(&Push::RangOff { who: 8 });
    r.frame();
    assert_eq!(desk().bell, None);
    r.push(&Push::Rings { who: 7, name: "Zoé".into() });
    press(&mut r, b"N");
    let call = r.call(talk::ANSWER);
    assert!(!said(call).open);
    r.push(&Push::Rings { who: 7, name: "Zoé".into() });
    r.now += talk::RINGS_MS;
    r.frame();
    assert_eq!(desk().bell, None, "too late");
}

#[test]
fn an_owner_gives_a_double_from_the_card() {
    let mut r = Run::new(false);
    r.push(&Push::Homes(vec![home(Owner::Me)]));
    r.frames(2);
    r.act();
    r.told();
    r.page(3, FromPage::HomeKey { id: 4, who: "Zoé".into(), give: true });
    let give = r.call(talk::KEY_GIVE);
    assert_eq!(serde_json::from_str::<talk::Key>(&give.body).unwrap(), talk::Key { home: 4, who: "Zoé".into() });
    r.answer(&give, &());
    r.push(&Push::Homes(vec![Home { keys: vec!["Zoé".into()], ..home(Owner::Me) }]));
    assert!(r.told().contains("\"keys\":[\"Zoé\"]"), "the card follows");
    r.page(4, FromPage::HomeKey { id: 4, who: "Zoé".into(), give: false });
    r.call(talk::KEY_TAKE);
}

#[test]
fn what_cannot_be_shown_brings_the_player_back() {
    let mut r = Run::new(false);
    r.push(&Push::Inside { home: 4, shell: 7, rev: 2, as_: As::Owner });
    let get = r.call(talk::SHELL_GET);
    r.says(get.number, false, "ce plan n'existe plus".into());
    r.frame();
    r.call(talk::LEAVE);
    assert!(!r.h.away());
}

#[test]
fn an_interior_is_drawn_saved_and_kept_through_a_lost_connection() {
    let mut r = Run::new(true);
    wish(Wish::Shells);
    r.frame();
    let shells = r.call(talk::SHELLS);
    r.answer(&shells, &Vec::<ShellCard>::new());
    assert_eq!(desk().mode(), Mode::Shells);
    r.page(1, FromPage::ShellNew {});
    r.frame();
    let edit = r.call(talk::EDIT);
    r.answer(&edit, &());
    r.push(&Push::Inside { home: 0, shell: 0, rev: 0, as_: As::Editor });
    r.until("drawing", |_| desk().mode() == Mode::Editor);
    r.frames(3);
    assert!(desk().overlay.is_some());
    // What undoes it does not last: the player died in there once.
    let me = r.g.player.unwrap();
    let told = r.g.hidden.len();
    assert_eq!(r.g.hidden.last(), Some(&(me, true)));
    r.frames(20);
    assert!(r.g.hidden.len() > told && r.g.hidden.last() == Some(&(me, true)));

    r.page(0, FromPage::Do(seventh_house::page::Do::Tool { tool: seventh_house::page::Tool::Wall }));
    assert!(r.told().contains("\"push\":\"editor\""));
    r.page(5, FromPage::Save { name: " Loft ".into() });
    let put = r.call(talk::PUT);
    let p: Put = serde_json::from_str(&put.body).unwrap();
    assert_eq!(p.what, What::Shell { id: 0, name: "Loft".into() });
    r.answer(&put, &Stored { at: p.of, id: Some(9) });
    assert!(r.told().contains("\"id\":9"));

    // The connection goes and comes back: the server has them at the door, the drawing goes on.
    r.h.lost();
    assert!(r.h.away() && desk().mode() == Mode::Editor);
    r.page(6, FromPage::Save { name: "Loft".into() });
    r.h.go_out(&mut r.g, Some(me));
    assert_eq!(r.g.hidden.last(), Some(&(me, false)));
    r.frames(1);
    let hello = r.call(talk::HELLO);
    r.answer(&hello, &Hello { admin: true });
    r.frames(3);
    r.call(talk::EDIT);
    assert_eq!(r.h.draft.as_ref().map(|d| (d.id, d.name.as_str())), Some((9, "Loft")));

    r.push(&Push::Inside { home: 0, shell: 0, rev: 0, as_: As::Editor });
    r.until("drawing again", |_| desk().mode() == Mode::Editor);
    r.page(0, FromPage::Leave {});
    r.frame();
    r.call(talk::LEAVE);
    assert_eq!(desk().mode(), Mode::None);
}

#[test]
fn the_drawing_comes_back_as_it_was_after_the_furniture_is_photographed() {
    let mut r = Run::new(true);
    let draw = |r: &mut Run| {
        r.h.draft = Some(Draft { id: 0, name: "Loft".into(), editor: Editor::new(Plan::default()), sent: None });
        r.push(&Push::Inside { home: 0, shell: 0, rev: 0, as_: As::Editor });
    };
    draw(&mut r);
    let (one, other) = (catalogue::all()[0].key, catalogue::all()[900].key);
    let dir = studio::tests::folder("editor");
    r.h.studio = studio::Studio::pretend(dir.clone(), &[one, other]);
    studio::tests::leaves(1);
    r.until("drawing", |_| desk().mode() == Mode::Editor);
    r.until("the interior", |r| r.h.scene.as_ref().unwrap().state() == State::Ready);
    // Live walls make models of their own ready, and hide each once it stands.
    let settle = |r: &mut Run| {
        let mut n = 0;
        r.until("all is still", |_| {
            n += 1;
            n > 400
        });
    };
    settle(&mut r);
    let drawn = r.h.draft.as_ref().unwrap().editor.plan().clone();
    let seen = |r: &Run| r.g.existing.iter().filter(|e| !r.g.unseen.contains(*e)).count();
    let below = |r: &Run| r.g.existing.iter().filter(|e| r.g.coords.get(*e).is_some_and(|at| at[2] < VOID[2] - 30.0 && at[0] > VOID[0] - 500.0)).count();
    let (from, before) = (r.g.shot, seen(&r));
    let pieces = |r: &Run| r.g.existing.iter().filter(|e| r.g.models.get(*e).is_some_and(|m| *m == one || *m == other)).count();

    r.told();
    r.page(0, FromPage::Pictures { keys: vec![one] });
    r.page(0, FromPage::Studio { on: true });
    r.until("an object", |r| pieces(r) > 0);
    assert!(below(&r) > 1, "it and its set");
    assert!(is_shooting() && desk().overlay.is_none() && r.g.shot != from);
    // What the hands still send is not for the drawing.
    r.page(0, FromPage::Do(seventh_house::page::Do::Undo {}));
    r.page(0, FromPage::Do(seventh_house::page::Do::Tool { tool: seventh_house::page::Tool::Wall }));
    r.until("the end", |r| !r.h.studio.is_on());
    r.until("the interior again", |r| r.h.scene.as_ref().unwrap().state() == State::Ready && below(r) == 0);
    settle(&mut r);
    assert!(!is_shooting() && desk().overlay.is_some());
    assert_eq!((r.h.draft.as_ref().unwrap().editor.plan(), r.g.shot, seen(&r), pieces(&r)), (&drawn, from, before, 0));
    let told = r.told();
    assert!(told.contains("\"on\":false") && told.contains(&format!("{one:016x}")) && !told.contains("\"push\":\"editor\""), "{told:.400}");

    // Left in the middle, or thrown out: nothing stays.
    for thrown in [false, true] {
        std::fs::remove_dir_all(&dir).unwrap_or_default();
        r.h.studio = studio::Studio::pretend(dir.clone(), &[one, other]);
        r.page(0, FromPage::Studio { on: true });
        r.until("an object", |r| pieces(r) > 0);
        let me = r.g.player.unwrap();
        if !thrown {
            r.h.lost();
            r.frame();
            assert!(r.h.studio.is_on(), "a lost connection does not stop it");
            r.net.state = ConnState::Welcomed { id: 1 };
            r.page(0, FromPage::Leave {});
            assert!(!is_shooting() && desk().mode() == Mode::None);
        }
        r.h.go_out(&mut r.g, Some(me));
        r.until("nothing left", |r| r.g.existing.len() == 1);
        assert!(!is_shooting() && !r.h.studio.is_on() && r.g.shot.is_none());
        draw(&mut r);
        r.until("drawing again", |_| desk().mode() == Mode::Editor);
    }
    std::fs::remove_dir_all(&dir).unwrap_or_default();
}

#[test]
fn a_wall_drawn_is_seen_before_the_button_is_let_go_and_stays() {
    let mut r = Run::new(true);
    r.page(1, FromPage::ShellNew {});
    r.frame();
    let edit = r.call(talk::EDIT);
    r.answer(&edit, &());
    r.push(&Push::Inside { home: 0, shell: 0, rev: 0, as_: As::Editor });
    r.until("drawing", |_| desk().mode() == Mode::Editor);
    r.frames(100);
    r.page(0, FromPage::Do(seventh_house::page::Do::Tool { tool: seventh_house::page::Tool::Wall }));
    let point = |r: &mut Run, x: f32, left: bool| {
        desk().hands.points.push(Point { at: (x, 0.5), off: false, left, right: false, middle: false });
        r.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let walls = |r: &Run| r.h.draft.as_ref().unwrap().editor.plan().walls.len();
    let pulled = |r: &Run| r.h.scene.as_ref().unwrap().pulled();
    point(&mut r, 0.45, false);
    point(&mut r, 0.45, true);
    for i in 0..60 {
        point(&mut r, 0.45 + i as f32 * 0.002, true);
    }
    assert!(r.h.draft.as_ref().unwrap().editor.draft().is_some() && walls(&r) == 4);
    assert!(pulled(&r), "the wall is seen while it is drawn");
    point(&mut r, 0.57, false);
    assert!(walls(&r) > 4 && pulled(&r), "it stays until the one really made stands");
    r.until("the wall", |r| !pulled(r));
    assert_eq!(r.h.scene.as_ref().unwrap().state(), State::Ready);
}

#[test]
fn a_home_is_put_where_the_administrator_stands() {
    let mut r = Run::new(true);
    r.page(2, FromPage::ShellPlace { id: 9 });
    assert_eq!(desk().mode(), Mode::HomeEdit);
    r.page(3, FromPage::HomeSave { id: 0, shell: 9, name: "Loft".into(), about: String::new(), price: 10, here: false });
    let put = r.call(talk::HOME_PUT);
    let edit: HomeEdit = serde_json::from_str(&put.body).unwrap();
    assert_eq!((edit.id, edit.shell, edit.door[2]), (0, 9, 9.0), "the ground under them");
    r.answer(&put, &Id { id: 12 });
    assert_eq!(desk().mode(), Mode::None);
}

#[test]
fn a_photo_is_made_of_the_picture_the_engine_leaves() {
    let raw: Vec<u8> = [16u32, 9].map(u32::to_le_bytes).concat().into_iter().chain(vec![90; 16 * 9 * 3]).collect();
    assert!(developed(&raw).unwrap().starts_with(&[0xFF, 0xD8]));
    assert!(developed(&raw[..40]).is_none() && developed(&[1, 2]).is_none());
}
