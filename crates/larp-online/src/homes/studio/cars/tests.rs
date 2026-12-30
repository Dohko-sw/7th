use super::super::tests::{folder, leaves};
use super::*;
use crate::house::scene::tests::fake;
use crate::remotes::fake::FakeGame;
use seventh_house::base64;
use seventh_house::talk::{self, Get, Piece, Put, Stored, What};
use std::path::Path;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

const SCREEN: f32 = 16.0 / 9.0;

/// One at a time: the pictures without anything of ours, and what the page asks, are one for all.
fn alone() -> MutexGuard<'static, ()> {
    let one = crate::homes::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    STOP.store(false, Ordering::Relaxed);
    OF.store(0, Ordering::Relaxed);
    one
}

/// The first of what is sold, by their models.
fn some(n: usize) -> Vec<u64> {
    all().take(n).map(|m| m.id).collect()
}

struct Trial {
    c: Cars,
    scene: Scene,
    g: FakeGame,
    now: u64,
    said: Vec<Value>,
    /// The vehicles there were, at most, at once; whether each new one falls.
    most: usize,
    falls: bool,
}

impl Trial {
    fn new(dir: &Path, but: &[u64]) -> Trial {
        leaves(1);
        let mut g = FakeGame::in_world();
        g.loaded_models.extend(all().map(|m| m.id));
        g.making_takes = 3;
        Trial { c: Cars::pretend(dir.to_path_buf(), but), scene: fake().0, g, now: 1_000, said: Vec::new(), most: 0, falls: false }
    }

    fn cars(&self) -> Vec<Entity> {
        self.g.existing.iter().copied().filter(|e| self.g.models.get(e).is_some_and(|m| vehicles::find(*m).is_some())).collect()
    }

    fn hear(&mut self) {
        let said = self.c.hear(&mut self.g, self.now);
        self.said.extend(said);
    }

    fn frame(&mut self) -> Option<String> {
        self.now += 16;
        self.hear();
        // The album takes no time of the game's.
        while self.c.out > 0 {
            std::thread::sleep(Duration::from_micros(200));
            self.hear();
        }
        self.scene.tick(self.now, &mut self.g);
        let over = self.c.frame(&mut self.g, self.now, SCREEN, &mut self.scene);
        if self.falls && matches!(self.c.run.as_ref().map(|r| &r.step), Some(Step::Settling { .. })) {
            for car in self.cars() {
                self.g.coords.get_mut(&car).unwrap()[2] -= 0.5;
            }
        }
        self.most = self.most.max(self.cars().len());
        over
    }

    /// Until it is over, as the homes have it: what the player is told, and the game's time it took.
    fn run(&mut self) -> (String, u64) {
        assert!(self.c.want(self.now), "there is something to do");
        let (start, from) = (Instant::now(), self.now);
        loop {
            if let Some(said) = self.frame() {
                self.c.off(&mut self.g, self.now);
                return (said, self.now - from);
            }
            assert!(start.elapsed().as_secs() < 60, "it does not end: {:?}", self.c.run.as_ref().map(|r| &r.step));
            if !matches!(self.scene.state(), State::Ready) {
                std::thread::sleep(Duration::from_micros(200));
            }
        }
    }

    fn until(&mut self, what: &str, is: impl Fn(&Trial) -> bool) {
        let start = Instant::now();
        while !is(self) {
            assert!(self.frame().is_none() && start.elapsed().as_secs() < 60, "{what}");
            std::thread::sleep(Duration::from_micros(100));
        }
    }
}

fn file(dir: &Path, model: u64, back: bool, kind: &str) -> PathBuf {
    dir.join(format!("{:016x}.{kind}", photo_key(model, back)))
}

fn is_photo(dir: &Path, model: u64, back: bool) -> bool {
    std::fs::read(file(dir, model, back, "jpg")).is_ok_and(|b| b.starts_with(&[0xFF, 0xD8]))
}

#[test]
fn each_vehicle_is_photographed_from_both_sides_and_none_stays() {
    let _one = alone();
    let (dir, but) = (folder("cars"), some(4));
    let mut t = Trial::new(&dir, &but);
    t.g.sizes.insert(but[1], ([-0.4, -1.1, -0.5], [0.4, 1.1, 0.6]));
    t.c.count(true);
    assert_eq!(left(), Some((all().count() - 4, all().count())));
    let (said, ms) = t.run();
    assert!(said.contains("sont photographiés"), "{said}");
    assert!((10_000..30_000).contains(&ms), "{ms} ms for four");
    assert!(but.iter().all(|m| is_photo(&dir, *m, false) && is_photo(&dir, *m, true)));
    assert_eq!((t.most, t.cars().len(), t.g.deleted.len()), (1, 0, 4), "one at a time, and none left");
    // In its first colours, everything off, and seen only once it is ready.
    assert_eq!(t.g.log.iter().filter(|l| l.starts_with("preset") && l.ends_with(" 0")).count(), 4);
    assert!(t.g.changed.contains(&Change::Lights(false)) && t.g.changed.contains(&Change::Engine(false)));
    assert!(!crate::homes::is_shooting() && !RUNS.load(Ordering::Relaxed));
    t.c.count(true);
    assert_eq!(left(), None, "the line goes with the last one");
    assert!(!t.c.want(t.now), "nothing is taken twice");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_camera_goes_around_the_vehicle_and_the_line_says_how_to_stop() {
    let _one = alone();
    let (dir, but) = (folder("sides"), some(1));
    let mut t = Trial::new(&dir, &but);
    t.c.count(true);
    assert!(t.c.want(t.now));
    t.until("the front", |t| t.c.run.as_ref().is_some_and(|r| matches!(r.step, Step::Taking { .. }) && r.job.sides.len() == 2));
    let front = t.g.shot.unwrap();
    assert!(front.pos[1] > AT[1] && front.pos[2] > AT[2] && front.pitch < 0.0);
    assert!(crate::homes::is_shooting(), "nothing of ours in the picture but the line under it");
    assert!(keys(b"W") && !STOP.load(Ordering::Relaxed), "the other keys do nothing");
    let car = t.cars()[0];
    let stood = t.g.coords[&car];
    t.until("the back", |t| t.c.run.as_ref().is_some_and(|r| matches!(r.step, Step::Taking { .. }) && r.job.sides.len() == 1));
    let back = t.g.shot.unwrap();
    assert!(back.pos[1] < AT[1] && ((front.yaw - back.yaw).abs() - 180.0).abs() < 0.01);
    assert_eq!((t.cars(), t.g.coords[&car]), (vec![car], stood), "it does not move");
    t.c.off(&mut t.g, t.now);
    assert!(t.cars().is_empty() && !crate::homes::is_shooting());
    assert!(!keys(&[super::super::ESCAPE]), "it is over: the keys are the game's");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escape_stops_it_and_it_goes_on_where_it_was() {
    let _one = alone();
    let (dir, but) = (folder("cars-stop"), some(3));
    let mut t = Trial::new(&dir, &but);
    assert!(t.c.want(t.now));
    t.until("the first one", |t| t.c.have.contains(&photo_key(but[0], false)) && t.c.have.contains(&photo_key(but[0], true)));
    t.until("the second one", |t| !t.cars().is_empty());
    assert!(keys(&[super::super::ESCAPE]));
    let said = t.frame().unwrap();
    assert!(said.contains("arrêtées") && said.contains(&format!("{} sur {}", all().count() - 2, all().count())), "{said}");
    t.c.off(&mut t.g, t.now);
    assert!(!t.c.is_on());
    // It may still be on its way: taken away as soon as it is there.
    for _ in 0..5 {
        (t.now, _) = (t.now + 16, t.hear());
    }
    assert!(t.cars().is_empty() && t.c.going.is_empty());
    let was = std::fs::read(file(&dir, but[0], false, "jpg")).unwrap();
    let deleted = t.g.deleted.len();
    t.run();
    assert_eq!(t.g.deleted.len(), deleted + 2, "the first one is not made again");
    assert!(but.iter().all(|m| is_photo(&dir, *m, false) && is_photo(&dir, *m, true)));
    assert_eq!(std::fs::read(file(&dir, but[0], false, "jpg")).unwrap(), was);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_model_that_never_comes_is_remembered_and_the_others_go_on() {
    let _one = alone();
    let (dir, but) = (folder("never"), some(5));
    let mut t = Trial::new(&dir, &but);
    // One the game does not know, and one it knows and never gives.
    t.g.unknown_models.insert(but[1]);
    t.g.loaded_models.remove(&but[1]);
    t.g.loaded_models.remove(&but[3]);
    let (said, ms) = t.run();
    assert!(said.contains("sont photographiés") && ms < 80_000, "{said} {ms}");
    for m in [but[1], but[3]] {
        assert!(file(&dir, m, false, "none").is_file() && file(&dir, m, true, "none").is_file());
    }
    assert!([0, 2, 4].iter().all(|i| is_photo(&dir, but[*i], true)));
    assert!(!t.c.want(t.now), "not asked again on this machine");
    std::fs::remove_dir_all(&dir).unwrap();

    // When none comes at all it is not the vehicles: it stops, and nothing is said to be missing.
    let but = some(20);
    let mut t = Trial::new(&dir, &but);
    t.g.loaded_models.clear();
    let (said, _) = t.run();
    assert!(said.contains("aucun véhicule n'arrive") && t.c.none.is_empty(), "{said}");
    // Nor when the vehicle itself never gets made; the one on its way is taken away once it is.
    let mut t = Trial::new(&dir, &but);
    t.g.making_takes = 800;
    let (said, _) = t.run();
    assert!(said.contains("aucun véhicule n'arrive"), "{said}");
    let start = Instant::now();
    while !t.c.going.is_empty() {
        (t.now, _) = (t.now + 600, t.hear());
        assert!(start.elapsed().as_secs() < 20);
    }
    assert!(t.cars().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_vehicle_that_falls_is_put_back_on_the_floor() {
    let _one = alone();
    let (dir, but) = (folder("falls"), some(1));
    let mut t = Trial::new(&dir, &but);
    t.falls = true;
    t.g.sizes.insert(but[0], ([-1.0, -2.0, -0.6], [1.0, 2.0, 0.8]));
    assert!(t.c.want(t.now));
    t.until("its photo", |t| matches!(t.c.run.as_ref().map(|r| &r.step), Some(Step::Still { .. })));
    let car = t.cars()[0];
    let at = t.g.coords[&car];
    assert!((at[2] - AT[2] - 0.6).abs() < 1e-3 && t.g.rotations[&car] == [0.0; 3], "{at:?}");
    assert!(t.g.frozen.contains(&car));
    t.falls = false;
    // The game takes it away in the middle: tried once more at the end.
    t.g.existing.remove(&car);
    let (said, _) = t.run();
    assert!(said.contains("sont photographiés") && is_photo(&dir, but[0], false) && is_photo(&dir, but[0], true));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn pictures_without_light_stop_it_and_those_too_bright_are_taken_again() {
    let _one = alone();
    for (what, why) in [(0, "pas laissé d'image"), (2, "noire")] {
        let dir = folder(&format!("cars-none{what}"));
        let mut t = Trial::new(&dir, &some(6));
        leaves(what);
        let (said, _) = t.run();
        assert!(said.contains(why) && t.c.none.is_empty() && t.cars().is_empty(), "{said}");
        assert!(t.g.deleted.len() <= 3, "three in a row are enough");
        let _ = std::fs::remove_dir_all(&dir);
    }
    let (dir, but) = (folder("cars-bright"), some(2));
    let mut t = Trial::new(&dir, &but);
    leaves(4);
    assert!(t.c.want(t.now));
    t.until("the last round", |t| t.c.run.as_ref().is_some_and(|r| r.last_round && !r.job.sides.is_empty()));
    let run = t.c.run.as_ref().unwrap();
    assert!(run.light < 0.5 && !t.c.have.contains(&photo_key(but[0], false)), "{}", run.light);
    leaves(1);
    t.run();
    assert!(but.iter().all(|m| is_photo(&dir, *m, false) && is_photo(&dir, *m, true)));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A server that keeps what it is sent, and the calls of one player to it.
#[derive(Default)]
struct Server {
    kept: Vec<(u64, Vec<u8>)>,
    up: Vec<u8>,
    calls: Calls,
    asked: usize,
}

impl Server {
    fn answer(&mut self, route: &str, body: &str) -> String {
        self.asked += 1;
        let piece = |all: &[u8], at: usize| {
            let data = base64::encode(&all[at..all.len().min(at + talk::PIECE)]);
            crate::homes::calls::json(&Piece { at, of: all.len(), data, rev: vehicles::PHOTOS })
        };
        match route {
            talk::PICTURES => {
                let get: Get = serde_json::from_str(body).unwrap();
                assert_eq!(get.id, vehicles::PHOTOS);
                piece(&self.kept.iter().flat_map(|k| k.0.to_le_bytes()).collect::<Vec<u8>>(), get.at)
            }
            talk::PICTURE_GET => {
                let get: Get = serde_json::from_str(body).unwrap();
                piece(&self.kept.iter().find(|k| k.0 == get.id as u64).unwrap().1, get.at)
            }
            talk::PUT => {
                let put: Put = serde_json::from_str(body).unwrap();
                if put.at == 0 {
                    self.up.clear();
                }
                self.up.extend(base64::decode(&put.data).unwrap());
                let What::Picture { key, made } = put.what else { panic!() };
                assert_eq!(made, vehicles::PHOTOS);
                let whole = self.up.len() == put.of;
                if whole {
                    self.kept.push((key, self.up.clone()));
                }
                crate::homes::calls::json(&Stored { at: self.up.len(), id: whole.then_some(key as i64) })
            }
            r => panic!("{r}"),
        }
    }

    fn talk(&mut self, t: &mut Trial, admin: bool, mut until: impl FnMut(&mut Trial, &Server) -> bool) {
        let start = Instant::now();
        while !until(t, self) {
            assert!(start.elapsed().as_secs() < 30, "{:?} {:?}", t.said, t.c.share);
            t.now += 16;
            t.hear();
            t.c.share(t.now, &mut self.calls, admin);
            for c in self.calls.take() {
                let body = self.answer(&c.route, &c.body);
                if let Some((then, got)) = self.calls.answer(c.number, true, &body, t.now) {
                    assert!(t.c.got(t.now, &then, &got), "{then:?}");
                }
            }
            std::thread::sleep(Duration::from_micros(200));
        }
    }
}

fn is(v: &Value, id: u64, back: bool) -> bool {
    v["push"] == "car.photo" && v["id"] == format!("{id:016x}") && v["back"] == back
}

/// `ui.photos`, from the server, from the folder, and what is nowhere.
#[test]
fn everyone_sees_the_photos_an_administrator_took() {
    let _one = alone();
    let (ana, zoe, but) = (folder("cars-ana"), folder("cars-zoe"), some(3));
    let mut a = Trial::new(&ana, &but);
    a.run();
    let theirs: HashSet<u64> = but.iter().flat_map(|m| [photo_key(*m, false), photo_key(*m, true)]).collect();
    a.c.have.retain(|k| theirs.contains(k));
    let mut server = Server::default();
    server.talk(&mut a, true, |_, s| s.kept.len() == 6);
    a.c.lost();
    server.calls = Calls::default();

    // Zoé is no administrator: at first nothing is asked of the server before the page shows some.
    let mut z = Trial::new(&zoe, &[]);
    z.c = Cars { dir: Some(zoe.clone()), ..Cars::default() };
    server.asked = 0;
    for _ in 0..20 {
        (z.now, _) = (z.now + 16, z.hear());
        z.c.share(z.now, &mut server.calls, false);
        assert!(server.calls.take().is_empty() && left().is_none());
    }
    let other = all().nth(9).unwrap().id;
    ask([but[1], other, 0xBAD].into_iter(), true);
    server.talk(&mut z, false, |t, _| t.said.len() == 3);
    let of = |t: &Trial, id: u64| t.said.iter().find(|v| is(v, id, true)).unwrap()["url"].clone();
    assert!(of(&z, but[1]).as_str().unwrap().starts_with("data:image/jpeg;base64,"));
    assert!(of(&z, other).is_null() && of(&z, 0xBAD).is_null(), "there is none anywhere");
    assert_eq!(server.kept.len(), 6);
    server.talk(&mut z, false, |_, _| is_photo(&zoe, but[1], true));
    assert_eq!(std::fs::read(file(&zoe, but[1], true, "jpg")).unwrap(), std::fs::read(file(&ana, but[1], true, "jpg")).unwrap());

    // The others follow, unasked; and all of them for who never opened the page.
    let all_six = |dir: &Path| theirs.iter().all(|k| photo_of(*k).is_some_and(|(id, back)| is_photo(dir, id, back)));
    server.talk(&mut z, false, |_, _| all_six(&zoe));
    let bob = folder("cars-bob");
    let mut b = Trial::new(&bob, &[]);
    b.c = Cars { dir: Some(bob.clone()), ..Cars::default() };
    server.calls = Calls::default();
    b.c.share(b.now, &mut server.calls, false);
    b.now += FETCH_AFTER_MS;
    server.talk(&mut b, false, |_, _| all_six(&bob));
    assert!(b.said.is_empty());

    // The next time it comes from the folder, without a server.
    let mut z = Trial::new(&zoe, &[]);
    z.c = Cars { dir: Some(zoe.clone()), ..Cars::default() };
    ask([but[1]].into_iter(), true);
    let start = Instant::now();
    while z.said.is_empty() {
        z.hear();
        assert!(start.elapsed().as_secs() < 20);
    }
    assert!(is(&z.said[0], but[1], true) && z.said[0]["url"].is_string());
    // A file that is no good is fetched again.
    std::fs::write(file(&zoe, but[1], true, "jpg"), "no").unwrap();
    z.said.clear();
    ask([but[1]].into_iter(), true);
    server.talk(&mut z, false, |t, _| !t.said.is_empty());
    assert!(z.said[0]["url"].is_string());

    // A server that refuses: there is none, and the page is told.
    z.said.clear();
    z.c = Cars { dir: Some(zoe.clone()), listed: true, album: Album::of(zoe.clone(), Kind::Cars), ..Cars::default() };
    z.c.share.kind = Kind::Cars;
    assert!(z.c.got(z.now, &For::CarPictures, &Err("route inconnue".into())));
    ask([other].into_iter(), false);
    z.hear();
    assert!(is(&z.said[0], other, false) && z.said[0]["url"].is_null());
    assert!(!z.c.got(z.now, &For::Pictures, &Err("non".into())), "the furniture's");
    for dir in [ana, zoe, bob] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_vehicles_this_game_does_not_have_are_said_once_when_it_can_be_known() {
    let _one = alone();
    let dir = folder("lacks");
    let looks = |t: &mut Trial| (0..200).filter_map(|_| t.c.look(&mut t.g)).collect::<Vec<_>>();
    let mut t = Trial::new(&dir, &[]);
    assert!(looks(&mut t).is_empty(), "all are there: nothing to say");
    let mut t = Trial::new(&dir, &[]);
    let gone = [some(1)[0], all().last().unwrap().id];
    t.g.unknown_models.extend(gone);
    assert_eq!(looks(&mut t), [gone.map(|id| format!("{id:016x}")).to_vec()]);
    let mut t = Trial::new(&dir, &[]);
    t.g.unknown_models.extend(all().skip(5).map(|m| m.id));
    assert!(looks(&mut t).is_empty(), "a list with almost nothing says nothing");
}
