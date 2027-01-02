use super::*;
use crate::house::scene::tests::fake;
use crate::net::ConnState;
use crate::remotes::fake::FakeGame;
use seventh_house::catalogue;
use seventh_house::talk::{Get, Piece, Put, Stored};
use seventh_proto::phone::Says;
use std::sync::{Mutex, MutexGuard};

/// The furniture one uses.
mod act;
mod census;
mod fridge;
mod arena;
mod doors;
mod drops;
mod things;
mod track;
mod bay;
mod manage;
mod guards;
mod stands;
mod locks;
mod stash;
mod ladder;
mod loot;

/// The desk is one for the whole program, and so is the picture without anything of ours.
pub(super) static ONE: Mutex<()> = Mutex::new(());

struct Run {
    g: FakeGame,
    h: Homes,
    net: Shared,
    now: u64,
    out: Vec<Call>,
    /// The vehicles the server knows.
    nets: Vec<(Entity, u16)>,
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
        let mut r = Run { g: FakeGame::in_world(), h, net, now: 1_000, out: Vec::new(), nets: Vec::new(), _one: one };
        r.frame();
        let hello = r.call(talk::HELLO);
        r.answer(&hello, &Hello { admin });
        let guards = r.call(talk::GUARDS);
        r.answer(&guards, &());
        let stands = r.call(talk::STANDS);
        r.answer(&stands, &());
        r
    }

    fn frame(&mut self) {
        self.now += 16;
        let ped = self.g.player.unwrap();
        self.h.hear(&mut self.g, self.now, &self.net);
        let mut out = Vec::new();
        let nets = &self.nets;
        self.h.find_boot(&mut self.g, self.now, ped, |car| nets.iter().find(|n| n.0 == car).map(|n| n.1));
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
            assert!(start.elapsed().as_secs() < 20, "{what}: {:?} {:?}", self.h.step, self.h.bay);
            // The walls are worked out on a thread of their own, slowly in a test: the game's clock
            // does not run ahead of them.
            let waits = matches!(self.h.step, Step::Coming { .. });
            std::thread::sleep(std::time::Duration::from_micros(if waits { 5_000 } else { 200 }));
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
    Home { id: 4, shell: 7, door: [1.0, 0.0, 9.0, 0.5], name: "Loft".into(), about: "Calme.".into(), price: 5_000, owner, tier: 1, rent: 0, rent_only: false, rented: false, photo: 0, key: false, keys: vec![], base: false, group: None, mine: false, site: None, unlocked: false, doors: vec![], bolts: false, flats: vec![], of: 0, block: None, unit: 0, who: None, bay: 0 }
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
    r.page(1, FromPage::ShellNew { ready: None });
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
        r.h.draft = Some(Draft { id: 0, name: "Loft".into(), editor: Editor::new(Plan::default()), sent: None, falls: 0 });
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

/// From the administrators' panel to the white room and back, whatever ends it.
#[test]
fn the_dealer_s_vehicles_are_photographed_from_the_panel_and_the_player_goes_back() {
    use seventh_house::vehicles;
    let model = vehicles::sold()[0].cars[0].id;
    let dir = studio::tests::folder("panel");
    let mut r = Run::new(true);
    let me = r.g.player.unwrap();
    r.g.loaded_models.insert(model);
    studio::tests::leaves(1);
    let cars = |r: &Run| r.g.existing.iter().filter(|e| r.g.models.get(*e) == Some(&model)).count();
    // The page of the interiors has nothing to do with it.
    desk().dead = true;
    for how in ["done", "escape", "lost", "thrown out", "the scene"] {
        std::fs::remove_dir_all(&dir).unwrap_or_default();
        r.h.cars = studio::Cars::pretend(dir.clone(), &[model]);
        r.out.clear();
        wish(Wish::Cars);
        r.frames(2);
        let edit = r.call(talk::EDIT);
        r.answer(&edit, &());
        r.push(&Push::Inside { home: 0, shell: 0, rev: 0, as_: As::Editor });
        assert_eq!(desk().busy.as_deref(), Some("Le studio photo se prépare…"));
        r.until("the vehicle", |r| cars(r) == 1);
        assert!(is_shooting() && r.h.draft.is_none() && desk().mode() == Mode::None && desk().busy.is_none(), "{how}");
        assert!(r.g.shot.is_some() && r.g.hidden.last().is_some());
        match how {
            "done" => r.until("the end", |r| !r.h.cars.is_on()),
            "escape" => assert!(cars_keys(&[crate::menu::vk::ESCAPE])),
            "lost" => {
                r.h.lost();
                r.frame();
                assert!(!r.h.cars.is_on() && cars(&r) == 0 && !is_shooting());
                // The server has them outside: it is told nothing.
                r.net.state = ConnState::Welcomed { id: 1 };
                r.frame();
                let hello = r.call(talk::HELLO);
                r.answer(&hello, &Hello { admin: true });
                assert!(r.out.iter().all(|c| c.route != talk::LEAVE));
            }
            "the scene" => {
                let d = &mut *desk();
                r.h.give_up("essai", r.now, d);
            }
            _ => {}
        }
        if !matches!(how, "lost" | "thrown out") {
            r.frames(3);
            let leave = r.call(talk::LEAVE);
            r.answer(&leave, &());
            assert!(!r.h.cars.is_on() && cars(&r) == 0 && !is_shooting() && !cars_keys(b"W"), "{how}");
        }
        r.h.go_out(&mut r.g, Some(me));
        r.until("nothing left", |r| r.g.existing.len() == 1);
        assert!(r.g.shot.is_none() && !is_shooting() && !r.h.away() && !r.h.cars.is_on() && desk().busy.is_none(), "{how}");
        assert_eq!(r.g.hidden.last(), Some(&(me, false)));
        assert!(!r.g.frozen.contains(&me));
    }
    // Not from a vehicle, nor by who is no administrator, nor when the server refuses.
    let car = [900, 0];
    r.h.cars = studio::Cars::pretend(dir.clone(), &[model]);
    r.g.seated.insert(me, (car, 0));
    wish(Wish::Cars);
    r.frames(3);
    assert!(!r.h.cars.is_on() && r.out.iter().all(|c| c.route != talk::EDIT));
    r.g.seated.clear();
    wish(Wish::Cars);
    r.frames(2);
    assert!(r.h.cars.is_on());
    r.until("it is refused for good", |r| {
        if let Some(at) = r.out.iter().position(|c| c.route == talk::EDIT) {
            let c = r.out.remove(at);
            r.says(c.number, false, "sors d'abord".into());
        }
        !r.h.cars.is_on()
    });
    assert!(r.h.step == Step::Out && r.h.edit == (0, 0));
    std::fs::remove_dir_all(&dir).unwrap_or_default();
    drop(r);
    let mut r = Run::new(false);
    r.h.cars = studio::Cars::pretend(dir, &[model]);
    wish(Wish::Cars);
    r.frames(3);
    assert!(!r.h.cars.is_on() && r.out.iter().all(|c| c.route != talk::EDIT));
}

/// The same way there and back for what the shops sell.
#[test]
fn the_shops_goods_are_photographed_from_the_panel_and_the_player_goes_back() {
    use seventh_proto::goods::Good;
    let (pistol, dir) = (Good::Weapon(0x5875_B5DC), studio::tests::folder("panel-goods"));
    let mut r = Run::new(true);
    let me = r.g.player.unwrap();
    r.g.loaded_models.extend([seventh_proto::wardrobe::MAN, 0x5875_B5DC]);
    studio::tests::leaves(1);
    desk().dead = true;
    for how in ["done", "escape", "lost"] {
        std::fs::remove_dir_all(&dir).unwrap_or_default();
        r.h.goods = studio::Goods::pretend(dir.clone(), &[pistol]);
        r.out.clear();
        wish(Wish::Clothes);
        r.frames(2);
        assert!(!r.h.goods.is_on() && r.out.iter().all(|c| c.route != talk::EDIT), "they all have theirs");
        wish(Wish::Goods);
        r.frames(2);
        let edit = r.call(talk::EDIT);
        r.answer(&edit, &());
        r.push(&Push::Inside { home: 0, shell: 0, rev: 0, as_: As::Editor });
        r.until("the studio", |_| is_shooting());
        assert!(r.h.draft.is_none() && desk().mode() == Mode::None && desk().busy.is_none(), "{how}");
        match how {
            "done" => r.until("the end", |r| !r.h.goods.is_on()),
            "escape" => assert!(goods_keys(&[crate::menu::vk::ESCAPE])),
            _ => {
                r.h.lost();
                r.frame();
                assert!(!r.h.goods.is_on() && !is_shooting());
                r.net.state = ConnState::Welcomed { id: 1 };
                r.frame();
                let hello = r.call(talk::HELLO);
                r.answer(&hello, &Hello { admin: true });
            }
        }
        if how != "lost" {
            r.frames(3);
            let leave = r.call(talk::LEAVE);
            r.answer(&leave, &());
        }
        assert!(!r.h.goods.is_on() && !is_shooting() && !goods_keys(b"W"), "{how}");
        r.h.go_out(&mut r.g, Some(me));
        r.until("nothing left", |r| r.g.existing.len() == 1);
        assert!(r.g.shot.is_none() && !r.h.away() && desk().busy.is_none(), "{how}");
        assert_eq!(r.g.hidden.last(), Some(&(me, false)));
    }
    std::fs::remove_dir_all(&dir).unwrap_or_default();
}

#[test]
fn a_wall_drawn_is_seen_before_the_button_is_let_go_and_stays() {
    let mut r = Run::new(true);
    r.page(1, FromPage::ShellNew { ready: None });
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
    r.page(3, FromPage::HomeSave { id: 0, shell: 9, name: "Loft".into(), about: String::new(), price: 10, here: false, base: false, tier: None, rent: None, sale: None, block: None });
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

// ---- a base's outside and its garage -----------------------------------------------------------

const HEAVY: u64 = 0x9132_b1fa_6b15_6c7c;

fn base() -> Home {
    let site = talk::Site { zone: vec![[-20.0, -20.0, 9.0], [40.0, -20.0, 9.0], [40.0, 40.0, 9.0]], garage: Some([10.0, 0.0, 9.0, 0.0]), exit: Some([20.0, 0.0, 9.0, 1.0]), ..talk::Site::default() };
    Home { base: true, mine: true, owner: Owner::Friend, group: Some("Les Deux".into()), site: Some(site), ..home(Owner::Friend) }
}

fn look_again(r: &mut Run) {
    r.now += LOOK_EVERY_MS;
    r.frames(2);
}

#[test]
fn a_vehicle_is_driven_in_and_comes_out_with_the_player_in_it() {
    let mut r = Run::new(false);
    let me = r.g.player.unwrap();
    r.push(&Push::Homes(vec![base()]));
    r.g.coords.insert(me, [10.0, 0.5, 10.0]);
    look_again(&mut r);
    assert_eq!(desk().offer.as_deref(), Some("Sortir un véhicule"), "on foot, the same point");
    let car = [77, 0];
    r.g.add_vehicle(car, HEAVY, [10.0, 0.5, 10.0]);
    r.g.seated.insert(me, (car, -1));
    r.h.rides = Some((car, Some(5)));
    r.frames(2);
    assert_eq!(desk().offer.as_deref(), Some("Ranger ce véhicule"));
    r.act();
    let put = r.call(talk::GARAGE_IN);
    assert_eq!(serde_json::from_str::<talk::ParkIn>(&put.body).unwrap(), talk::ParkIn { home: 4, net: 5, spot: None });
    r.says(put.number, false, "ce véhicule est une épave".into());
    r.frames(2);
    assert!(r.g.existing.contains(&car) && desk().offer.is_some(), "refused, it goes on");
    r.act();
    let put = r.call(talk::GARAGE_IN);
    r.answer(&put, &Id { id: 3 });
    r.frame();
    assert!(r.g.existing.contains(&car), "not with the player in it");
    r.g.seated.remove(&me);
    r.h.rides = None;
    r.frames(2);
    assert!(!r.g.existing.contains(&car));

    r.g.coords.insert(me, [20.0, 0.5, 10.0]);
    look_again(&mut r);
    assert_eq!(desk().offer, None, "nothing shows where they come out");
    r.g.coords.insert(me, [10.0, 0.5, 10.0]);
    look_again(&mut r);
    assert_eq!(desk().offer.as_deref(), Some("Sortir un véhicule"));
    r.act();
    let list = r.call(talk::GARAGE);
    let bob = |id, model| talk::Parked { id, model, by: "Bob".into(), out: false };
    r.answer(&list, &vec![bob(3, HEAVY), bob(4, 1)]);
    assert!(desk().mode() == Mode::Garage && r.told().contains("Emerus"), "which one is asked");
    r.page(8, FromPage::GarageOut { id: 3 });
    let out = r.call(talk::GARAGE_OUT);
    let state = base64::encode(&seventh_proto::condition::Condition::default().encode());
    r.g.loaded_models.insert(HEAVY);
    r.answer(&out, &talk::Fetched { car: 3, model: HEAVY, look: 7, state });
    assert_eq!(desk().mode(), Mode::None);
    r.frames(400);
    let (new, seat) = r.g.seated[&me];
    assert!(seat == -1 && r.g.existing.contains(&new) && r.g.hidden.last() == Some(&(new, false)), "{:?}", r.g.hidden);
    assert!(r.out.iter().all(|c| c.route != talk::GARAGE_IS), "the server does not know it yet");
    r.h.rides = Some((new, Some(9)));
    r.frames(2);
    let is = r.call(talk::GARAGE_IS);
    assert_eq!(serde_json::from_str::<talk::Drives>(&is.body).unwrap(), talk::Drives { car: 3, net: 9 });
}

#[test]
fn a_garage_is_only_for_those_with_the_keys_and_a_way_out_must_be_free() {
    let mut r = Run::new(false);
    let me = r.g.player.unwrap();
    r.push(&Push::Homes(vec![Home { mine: false, owner: Owner::Other, ..base() }]));
    r.g.coords.insert(me, [10.0, 0.5, 10.0]);
    look_again(&mut r);
    assert!(desk().offer.is_none() && desk().overlay.is_none() && r.h.marks.len() == 1);
    r.push(&Push::Homes(vec![base()]));
    look_again(&mut r);
    r.act();
    r.g.street = vec![crate::crowd::Near { handle: [5, 0], id: 5, kind: crate::crowd::Kind::Vehicle, model: 1, pos: [21.0, 0.0, 9.5], heading: 0.0, mission: false, player: false, dead: false, train: false, ride: None }];
    let list = r.call(talk::GARAGE);
    r.answer(&list, &vec![talk::Parked { id: 3, model: HEAVY, by: "Bob".into(), out: false }]);
    assert!(r.out.is_empty() && desk().mode() == Mode::None, "the only one would come out at once, but for this one in the way");
    r.g.street.clear();
    r.act();
    let list = r.call(talk::GARAGE);
    r.answer(&list, &vec![talk::Parked { id: 3, model: HEAVY, by: "Bob".into(), out: false }]);
    assert_eq!(serde_json::from_str::<talk::Pick>(&r.call(talk::GARAGE_OUT).body).unwrap(), talk::Pick { home: 4, car: 3 });
    assert_eq!(desk().mode(), Mode::None, "nothing to choose");
}

#[test]
fn a_base_is_drawn_from_above_and_the_administrator_is_back_where_they_stood() {
    let mut r = Run::new(true);
    let me = r.g.player.unwrap();
    r.g.ground = Some(9.0);
    let stood = r.g.coords[&me];
    manage::open_old(&mut r);
    assert_eq!(desk().mode(), Mode::Bases);
    let shells = r.call(talk::SHELLS);
    r.answer(&shells, &vec![ShellCard { id: 7, name: "Dock".into(), rev: 1, homes: 0 }]);
    r.page(1, FromPage::SiteNew { shell: None, house: false, block: false });
    assert!(desk().mode() == Mode::Site && r.g.shot.is_some() && r.told().contains("\"push\":\"site\""));
    let save = FromPage::HomeSave { id: 0, shell: 7, name: "Le Dock".into(), about: String::new(), price: 5_000, here: false, base: true, tier: None, rent: None, sale: None, block: None };
    r.page(2, save.clone());
    assert!(r.out.is_empty() && r.told().contains("entrée"));
    r.page(0, FromPage::SiteDo(seventh_house::edit::YardDo::Step { step: seventh_house::edit::YardStep::Door }));
    let point = |left| Point { at: (0.5, 0.5), off: false, left, right: false, middle: false };
    for left in [false, true, false] {
        desk().hands.points.push(point(left));
        r.frame();
    }
    // Far away the body follows the camera, unseen.
    desk().hands.held = vec![b'Z'];
    r.frames(400);
    desk().hands.held.clear();
    assert!(near(r.g.coords[&me], stood) > 20.0);
    r.page(3, save);
    let put = r.call(talk::HOME_PUT);
    let edit: HomeEdit = serde_json::from_str(&put.body).unwrap();
    assert!(near(xyz(edit.door), [stood[0], stood[1], 9.0]) < 0.5 && edit.site == Some(talk::Site::default()), "{edit:?}");
    r.answer(&put, &Id { id: 4 });
    r.frame();
    assert_eq!((desk().mode(), r.g.shot.is_none()), (Mode::None, true));
    assert_eq!(xyz(r.h.trip.take().unwrap()), stood);
}

#[test]
fn a_house_of_the_map_starts_with_its_grounds_and_picks_its_doors() {
    use seventh_house::edit::{YardDo, YardStep};
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    let me = r.g.player.unwrap();
    let [x, y, _] = r.g.coords[&me];
    let door = |id: u64, dx: f32| crate::natives::MapDoor { id, at: [x + dx, y, 9.0], flags: 0 };
    r.g.map_doors = vec![door(1, 2.0), door(2, 90.0)];
    r.page(1, FromPage::SiteNew { shell: None, house: true, block: false });
    assert_eq!(r.h.works.as_ref().unwrap().yard.step_now(), YardStep::Zone);
    let told = r.told();
    assert!(told.contains("\"shell\":0") && told.contains("\"base\":false"), "{told}");
    let zone = [[-6.0, -6.0], [6.0, -6.0], [6.0, 6.0], [-6.0, 6.0]].map(|c| [x + c[0], y + c[1], 9.0]).to_vec();
    let at = [x, y - 4.0, 9.0, 0.0];
    r.h.works.as_mut().unwrap().yard = seventh_house::edit::Yard::new(at, Some(at), &talk::Site { zone, ..Default::default() });
    r.frames(80);
    r.page(0, FromPage::SiteDo(YardDo::All));
    let save = FromPage::HomeSave { id: 0, shell: 0, name: "Villa".into(), about: String::new(), price: 5_000, here: false, base: false, tier: None, rent: Some(90), sale: Some(false), block: None };
    r.page(2, save);
    let edit: HomeEdit = serde_json::from_str(&r.call(talk::HOME_PUT).body).unwrap();
    assert_eq!((edit.shell, edit.rent, edit.sale), (talk::NO_SHELL, Some(90), Some(false)));
    assert_eq!(edit.site.unwrap().doors.iter().map(|d| d.id).collect::<Vec<_>>(), [1], "only what is on the grounds");
}

#[test]
fn a_house_one_walks_into_is_kept_without_a_door_and_offered_at_its_own() {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    let me = r.g.player.unwrap();
    let [x, y, z] = r.g.coords[&me];
    r.page(1, FromPage::SiteNew { shell: None, house: true, block: false });
    let zone = [[-6.0, -6.0], [6.0, -6.0], [6.0, 6.0], [-6.0, 6.0]].map(|c| [x + c[0], y + c[1], 9.0]).to_vec();
    r.h.works.as_mut().unwrap().yard = seventh_house::edit::Yard::new([x, y, 9.0, 0.0], None, &talk::Site { zone: zone.clone(), ..Default::default() });
    let save = |shell| FromPage::HomeSave { id: 0, shell, name: "Villa".into(), about: String::new(), price: 5_000, here: false, base: false, tier: None, rent: None, sale: Some(true), block: None };
    r.page(2, save(7));
    assert!(r.out.is_empty() && r.told().contains("a besoin d'une porte"), "an interior of ours has a way in");
    r.page(3, save(0));
    let edit: HomeEdit = serde_json::from_str(&r.call(talk::HOME_PUT).body).unwrap();
    assert!(near(xyz(edit.door), [x, y, 9.0]) < 0.1 && edit.site.as_ref().unwrap().walk_in, "{edit:?}");

    // For who plays: no circle in the middle of the living room, and the sale at the real door.
    drop(r);
    let mut r = Run::new(false);
    let floor = z - 1.0;
    let door = talk::Leaf { id: 1, at: [x + 6.0, y, floor] };
    let site = talk::Site { zone, doors: vec![door], walk_in: true, ..Default::default() };
    let villa = Home { shell: talk::NO_SHELL, door: [x, y, floor, 0.0], site: Some(site), ..home(Owner::Free) };
    r.push(&Push::Homes(vec![villa.clone()]));
    r.frames(60);
    assert!(r.h.marks.is_empty() && desk().offer.is_none(), "{:?}", desk().offer);
    let me = r.g.player.unwrap();
    r.g.coords.insert(me, [x + 5.5, y, z]);
    r.frames(60);
    assert!(desk().offer.as_deref().is_some_and(|o| o.contains("à vendre")), "{:?}", desk().offer);
    // Somebody's: nothing is offered there any more.
    r.push(&Push::Homes(vec![Home { owner: Owner::Other, ..villa }]));
    r.frames(60);
    assert_eq!(desk().offer, None);
}

#[test]
fn a_home_is_given_a_garage_and_parking_places_from_the_list() {
    use seventh_house::edit::{YardDo, YardStep};
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    let loft = Home { door: [0.0, -8.0, 9.0, 0.5], ..home(Owner::Other) };
    r.push(&Push::Homes(vec![loft.clone(), Home { id: 5, ..base() }]));
    manage::open_old(&mut r);
    let shells = r.call(talk::SHELLS);
    r.answer(&shells, &vec![ShellCard { id: 7, name: "Dock".into(), rev: 1, homes: 0 }]);
    let told = r.told();
    assert!(told.contains("\"kind\":\"home\"") && told.contains("\"garage\":false,\"cars\":0,\"spots\":0"), "the home too: {told}");
    assert!(told.contains("\"kind\":\"base\"") && told.contains("\"garage\":true,\"cars\":0,\"spots\":0"));
    r.page(1, FromPage::SiteOpen { id: 4 });
    assert!(desk().mode() == Mode::Site && r.told().contains("\"step\":\"garage\""));
    let save = FromPage::HomeSave { id: 4, shell: 7, name: "Loft".into(), about: "Calme.".into(), price: 5_000, here: false, base: false, tier: None, rent: None, sale: None, block: None };
    arena::step(&mut r, YardStep::Spots);
    for x in [-6.0, -3.0, -4.0] {
        arena::click(&mut r, x, 6.0);
    }
    assert!(r.told().contains("\"spots\":2"), "the third press took the one it was on");
    arena::click(&mut r, 0.0, 6.0);
    arena::click(&mut r, 1.6, 6.0);
    r.page(2, save.clone());
    assert!(r.out.is_empty() && r.told().contains("se toucheraient"));
    arena::picture(&mut r, "site-crowded");
    r.page(0, FromPage::SiteDo(YardDo::Delete));
    // Places are enough, without grounds nor a garage; the drawing goes on when the server refuses.
    r.page(3, save.clone());
    let put = r.call(talk::HOME_PUT);
    let edit: HomeEdit = serde_json::from_str(&put.body).unwrap();
    let site = edit.site.unwrap();
    assert!((edit.id, edit.base) == (4, Some(false)) && near(xyz(edit.door), xyz(loft.door)) < 0.01);
    assert!(site.spots.len() == 3 && site.zone.is_empty() && site.garage.is_none() && site.exit.is_none(), "{site:?}");
    r.says(put.number, false, "réessaie".into());
    assert!(r.h.works.is_some());
    arena::step(&mut r, YardStep::Garage);
    arena::click(&mut r, 8.0, 0.0);
    r.page(4, save.clone());
    assert!(r.out.is_empty() && r.told().contains("sa sortie"));
    arena::step(&mut r, YardStep::Exit);
    arena::click(&mut r, 8.0, 6.0);
    arena::step(&mut r, YardStep::Spots);
    desk().hands.points.push(Point { at: (0.8, 0.3), off: false, left: false, right: false, middle: false });
    arena::picture(&mut r, "site-spots");
    r.page(5, save);
    let put = r.call(talk::HOME_PUT);
    let site = serde_json::from_str::<HomeEdit>(&put.body).unwrap().site.unwrap();
    assert!(site.garage.is_some() && site.exit.is_some() && site.spots.len() == 3);
    r.answer(&put, &Id { id: 4 });
    r.frames(2);
    assert!(r.h.works.is_none() && desk().mode() == Mode::None);

    // What the server has now is what the list says, and what is drawn again.
    r.push(&Push::Homes(vec![Home { site: Some(site), ..loft }]));
    manage::open_old(&mut r);
    assert!(r.told().contains("\"garage\":true,\"cars\":0,\"spots\":3"));
    r.page(6, FromPage::SiteOpen { id: 4 });
    let told = r.told();
    assert!(told.contains("\"spots\":3,\"chests\":0") && told.contains("\"dirty\":false"), "{told}");
}

#[test]
fn the_largest_outside_fits_a_call() {
    let far = [-4_321.123_4, -3_210.987_6, 123.456_78, -1.234_567_8];
    let zone = vec![xyz(far); *talk::CORNERS.end()];
    // Every door is of a flat, and every flat has all it can have.
    let flats = (1..=talk::MOST_FLATS).map(|n| {
        let doors = vec![u64::MAX; talk::MOST_DOORS * n / talk::MOST_FLATS - talk::MOST_DOORS * (n - 1) / talk::MOST_FLATS];
        talk::Flat { n: n as u8, doors, way: Some(far), shell: i64::MAX, chest: Some(xyz(far)) }
    });
    let site = Some(talk::Site {
        zone,
        garage: Some(far),
        exit: Some(far),
        spots: vec![far; talk::MOST_SPOTS],
        doors: vec![talk::Leaf { id: u64::MAX, at: xyz(far) }; talk::MOST_DOORS],
        walk_in: true,
        chests: vec![xyz(far); talk::MOST_CHESTS],
        flats: flats.collect(),
    });
    let (name, about) = ("é".repeat(talk::MOST_NAME), "é".repeat(talk::MOST_ABOUT));
    let edit = HomeEdit { id: i64::MAX, shell: i64::MAX, door: far, name, about, price: 50_000_000, base: Some(true), tier: Some(3), site, rent: None, sale: None, block: None };
    let long = calls::json(&edit).len();
    assert!(long <= seventh_proto::phone::MOST_CALL, "{long}");
}

#[test]
fn drawing_a_base_ends_with_the_right_to() {
    let mut r = Run::new(true);
    r.g.ground = Some(9.0);
    r.page(1, FromPage::SiteNew { shell: None, house: false, block: false });
    assert!(r.h.works.is_some());
    r.push(&Push::Admin(false));
    r.frames(2);
    assert!(r.h.works.is_none() && desk().mode() == Mode::None && r.h.trip.is_some());
}
