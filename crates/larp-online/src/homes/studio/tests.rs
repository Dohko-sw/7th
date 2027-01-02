use super::set::{ALONE, CLASSES, SIDE, Seen};
use super::*;
use crate::house::scene::tests::fake;
use crate::photo::Frame;
use crate::remotes::fake::FakeGame;
use std::cell::Cell;
use std::path::Path;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

const WIDE: f32 = 16.0 / 9.0;

thread_local! {
    /// What the engine leaves to the test of this thread: nothing (0), a picture with something
    /// everywhere (1), a black one (2), one too bright to be told anything from (3), or one that is
    /// all white (4).
    static LEAVES: Cell<u8> = const { Cell::new(1) };
}

/// An engine's camera for the tests: each says with [`leaves`] what comes.
fn camera(path: &Path, f: Frame, _: usize) -> bool {
    let (w, h) = ((f.width * 300.0) as usize, ((f.bottom - f.top) * 300.0) as usize);
    let object = if LEAVES.get() == 3 { 255 } else { 40 };
    let value = |i: usize| if (i % w) % 9 < 4 && (i / w) % 9 < 4 { object } else { 150 };
    let rgb: Vec<u8> = match LEAVES.get() {
        0 => return true,
        4 => vec![255; w * h * 3],
        1 | 3 => (0..w * h).flat_map(|i| [value(i); 3]).collect(),
        _ => vec![0; w * h * 3],
    };
    std::fs::write(path, [[w as u32, h as u32].map(u32::to_le_bytes).concat(), rgb].concat()).is_ok()
}

pub(crate) fn leaves(what: u8) {
    crate::photo::set_camera(camera);
    LEAVES.set(what);
}

pub(crate) fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("7th-pieces-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

struct Trial {
    s: Studio,
    scene: Scene,
    g: FakeGame,
    d: Desk,
    now: u64,
}

/// One at a time: the picture without anything of ours is one for the whole program.
fn alone() -> MutexGuard<'static, ()> {
    crate::homes::tests::ONE.lock().unwrap_or_else(|e| e.into_inner())
}

impl Trial {
    fn new(dir: &Path, but: &[u64]) -> Trial {
        leaves(1);
        let mut d = Desk::new();
        d.ready = true;
        Trial { s: Studio::pretend(dir.to_path_buf(), but), scene: fake().0, g: FakeGame::in_world(), d, now: 1_000 }
    }

    fn start(&mut self) {
        self.s.start(self.now, &mut self.scene, &mut self.d);
    }

    fn frame(&mut self) -> Has {
        self.now += 16;
        self.s.hear(&mut self.d);
        // The album takes no time of the game's.
        while self.s.out > 0 {
            std::thread::sleep(Duration::from_millis(1));
            self.s.hear(&mut self.d);
        }
        self.scene.tick(self.now, &mut self.g);
        let has = self.s.frame(&mut self.g, self.now, WIDE, &mut self.scene, &mut self.d);
        if let Has::Picture(_) = has {
            self.scene.show(&Plan::default(), VOID);
        }
        has
    }

    /// Until it is over; how many of its objects there were at most, and the game's time it took.
    fn run(&mut self) -> (usize, u64) {
        let (start, from, mut most) = (Instant::now(), self.now, 0);
        while self.s.is_on() {
            self.frame();
            most = most.max(self.pieces());
            assert!(start.elapsed().as_secs() < 60, "it does not end");
            std::thread::sleep(Duration::from_micros(100));
        }
        (most, self.now - from)
    }

    /// The interior is drawn on a thread of its own; then no object is left.
    fn cleared(&mut self) {
        let start = Instant::now();
        while self.pieces() > 0 || self.scene.state() != State::Ready {
            self.frame();
            assert!(start.elapsed().as_secs() < 30, "{} left, {:?}", self.pieces(), self.scene.state());
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Objects of the catalogue in the world.
    fn pieces(&self) -> usize {
        self.g.existing.iter().filter(|e| self.g.models.get(*e).is_some_and(|m| catalogue::find(*m).is_some())).count()
    }

    fn told(&mut self) -> String {
        self.d.take_out().into_iter().filter_map(|t| if let larp_phone::Tell::Say(s) = t { Some(s) } else { None }).collect()
    }
}

fn some(n: usize) -> Vec<u64> {
    let all = catalogue::games();
    (0..n).map(|i| all[i * all.len() / n].key).collect()
}

#[test]
fn what_has_no_photo_is_photographed_and_kept_and_nothing_stays_in_the_world() {
    let _one = alone();
    let (dir, mut but) = (folder("run"), some(30));
    // And many of one size, which go in one picture.
    let alike = catalogue::games().iter().filter(|o| set::class(&set::guess(o)) == 6 && !but.contains(&o.key)).map(|o| o.key);
    but.extend(alike.take(40).collect::<Vec<_>>());
    let mut t = Trial::new(&dir, &but);
    // One the game does not know, and one it knows and never makes: remembered, not asked again.
    t.g.unknown_models.insert(but[3]);
    t.s.ask(vec![but[0], but[3]], &mut t.d);
    assert!(!t.told().contains("pictures"), "none is there yet");
    t.start();
    let (most, ms) = t.run();
    assert!(most > 10 && ms < 90_000, "{most} at once, {ms} ms");
    let told = t.told();
    assert!(told.contains("\"on\":true") && told.contains("photographiés"), "{told:.300}");
    assert!(told.contains(&format!("{{\"key\":\"{:016x}\",\"picture\":\"data:image/jpeg", but[0])), "said as soon as it is there");
    assert!(told.contains(&format!("{{\"key\":\"{:016x}\",\"picture\":null", but[3])));
    assert!(!told.contains(&format!("{:016x}", but[1])), "nobody asked for that one");
    t.cleared();
    let missing = but.remove(3);
    for k in &but {
        assert!(std::fs::read(dir.join(format!("{k:016x}.jpg"))).unwrap().starts_with(&[0xFF, 0xD8]));
    }
    assert!(dir.join(format!("{missing:016x}.none")).is_file());
    assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|f| f.path().extension().is_some_and(|e| e != "part")));

    // The next game finds them; a half written one is not taken for a photo.
    std::fs::write(dir.join("00.part"), "half").unwrap();
    std::fs::write(dir.join(format!("{:016x}.jpg", but[5])), []).unwrap();
    let mut t = Trial::new(&dir, &[]);
    t.s = Studio { dir: Some(dir.clone()), ..Studio::default() };
    t.s.open(&mut t.d);
    t.s.ask(vec![but[0], missing, 0xBAD], &mut t.d);
    let start = Instant::now();
    while !t.told().contains("data:image/jpeg") {
        t.s.hear(&mut t.d);
        assert!(start.elapsed().as_secs() < 20);
    }
    assert_eq!((t.s.have.len(), t.s.none.len()), (but.len() - 1, 1));
    assert!(!dir.join("00.part").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_the_lamps_of_the_set_light_the_objects() {
    let _one = alone();
    let dir = folder("lamps");
    let mut t = Trial::new(&dir, &some(60));
    t.start();
    let start = Instant::now();
    let objects = loop {
        t.frame();
        if let Some(Step::Still { sheet, .. }) = t.s.run.as_ref().map(|r| &r.step) {
            break sheet.models.len();
        }
        assert!(start.elapsed().as_secs() < 60, "they never stand");
        std::thread::sleep(Duration::from_micros(100));
    };
    t.g.lights.clear();
    t.scene.tick(t.now, &mut t.g);
    assert!(!t.g.lights.is_empty() && t.g.lights.len() % objects == 0, "an editor's even lights would drown them");
    t.s.off(&mut t.g);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stopped_it_goes_on_where_it_was() {
    let _one = alone();
    let (dir, but) = (folder("stop"), some(90));
    let mut t = Trial::new(&dir, &but);
    t.start();
    let before = t.s.have.len();
    let start = Instant::now();
    while t.s.have.len() == before {
        t.frame();
        assert!(t.s.is_on() && start.elapsed().as_secs() < 60, "nothing comes: {}", t.told());
        std::thread::sleep(Duration::from_micros(100));
    }
    t.s.stop(&mut t.g, t.now);
    assert!(matches!(t.frame(), Has::Picture(_)), "the interior comes back behind it");
    t.run();
    let done = t.s.have.len() - before;
    assert!(done > 0 && done < 90, "{done}");
    t.start();
    t.run();
    assert_eq!(t.s.have.len(), catalogue::games().len());
    t.cleared();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_engine_that_leaves_no_picture_ends_it_and_says_so_once() {
    let _one = alone();
    for (what, why) in [(0, "pas laissé d'image"), (2, "noire")] {
        let dir = folder(&format!("none{what}"));
        let mut t = Trial::new(&dir, &some(60));
        leaves(what);
        t.start();
        t.run();
        t.cleared();
        let told = t.told();
        assert_eq!(told.matches("\"push\":\"told\"").count(), 1, "{told}");
        assert!(told.contains(why) && told.ends_with(&format!("\"done\":{},\"of\":{}}}", t.s.have.len(), catalogue::games().len())), "{told}");
        assert_eq!(t.s.none.len(), 0, "nothing is said to be missing");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_game_that_shows_nothing_at_all_does_not_empty_the_catalogue() {
    let _one = alone();
    let dir = folder("all");
    let all: Vec<u64> = catalogue::games().iter().map(|o| o.key).collect();
    let mut t = Trial::new(&dir, &all);
    t.g.unknown_models.extend(all);
    t.start();
    t.run();
    assert!(t.s.none.is_empty() && !dir.exists());
    assert!(t.told().contains("presque aucun meuble"));
}

/// What the first photos of the game were: a dim wall, and a light object with four times its light.
#[test]
fn a_light_object_before_a_dim_wall_keeps_its_shape() {
    let bounds = ([-0.4, -0.4, 0.0], [0.4, 0.4, 0.8]);
    let class = set::class(&bounds);
    let (item, cut) = set::stand(class, 0, 7, &bounds, WIDE);
    let shot = |object: [u8; 3], wall: [u8; 3], strict: bool| {
        let mut raw = picture(&[(item, bounds)], WIDE, object);
        for p in raw[8..].chunks_exact_mut(3).filter(|p| **p == [150, 140, 120]) {
            p.copy_from_slice(&wall);
        }
        set::cut_all(&raw, set::frame(WIDE), &[cut], strict).unwrap().photos.remove(0).1
    };
    let at = |s: Seen<Vec<u8>>| match s {
        Seen::Photo(p) => {
            let mid = (SIDE * SIDE / 2 + SIDE / 2) * 3;
            ([p[mid], p[mid + 1], p[mid + 2]], p[1])
        }
        s => panic!("{s:?}"),
    };
    // A white, a cream and a grey one: told from one another, none at the end of the scale.
    let [white, cream, grey] = [[170, 170, 170], [165, 150, 120], [90, 90, 90]].map(|c| at(shot(c, [66, 66, 68], true)));
    assert!((220..245).contains(&white.0[0]) && white.1 > 70, "{white:?}");
    assert!(cream.0[0] < 245 && cream.0[2] < cream.0[0] - 30, "{cream:?}");
    assert!(grey.0[1] < white.0[1] - 50, "{grey:?}");
    // Nothing can be told from what the picture itself has lost: again with less light, then as it is.
    assert_eq!(shot([255; 3], [66; 3], true), Seen::Burnt);
    assert!(at(shot([255; 3], [66; 3], false)).0[0] < 245);
}

/// One dark corner is not the end of it, nor one bad picture.
#[test]
fn what_is_too_bright_is_taken_again_and_a_dark_corner_stops_nothing() {
    let _one = alone();
    let dir = folder("bright");
    let but = some(60);
    let mut t = Trial::new(&dir, &but);
    leaves(3);
    t.start();
    let start = Instant::now();
    while !t.s.run.as_ref().is_some_and(|r| r.last_round) {
        t.frame();
        assert!(t.s.is_on() && start.elapsed().as_secs() < 60, "{}", t.told());
    }
    let run = t.s.run.as_ref().unwrap();
    assert!(run.light < 0.5 && t.s.have.len() < catalogue::games().len(), "{}", run.light);
    t.run();
    assert_eq!((t.s.have.len(), t.s.none.len()), (catalogue::games().len(), 0));
    std::fs::remove_dir_all(&dir).unwrap();

    let bounds = ([-0.4, -0.4, 0.0], [0.4, 0.4, 0.8]);
    let class = set::class(&bounds);
    let two = [0, 1].map(|i| set::stand(class, i, i as u64, &bounds, WIDE));
    let mut raw = picture(&two.map(|t| (t.0, bounds)), WIDE, [90; 3]);
    // The second one's wall has no light at all.
    let w = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    let half = w / set::holds(class, WIDE) * 3;
    for (i, p) in raw[8..].chunks_exact_mut(3).enumerate() {
        if i % w > half && *p == [150, 140, 120] {
            p.copy_from_slice(&[3; 3]);
        }
    }
    let d = set::cut_all(&raw, set::frame(WIDE), &two.map(|t| t.1), true).unwrap();
    assert!(d.blank.is_none() && d.photos.iter().all(|p| matches!(p.1, Seen::Photo(_))), "{}", d.says);
}

/// Two administrators and a server that keeps what it is sent.
#[test]
fn one_takes_the_photos_and_the_other_has_them() {
    use super::super::calls::{For, Got};
    use seventh_house::base64;
    use seventh_house::talk::{self, Get, Piece, Put, Stored, What};
    let _one = alone();
    let but = some(12);
    let mut kept: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut up: Vec<u8> = Vec::new();
    let mut serve = |route: &str, body: &str| -> String {
        let piece = |all: &[u8], at: usize| {
            let data = base64::encode(&all[at..all.len().min(at + talk::PIECE)]);
            super::super::calls::json(&Piece { at, of: all.len(), data, rev: set::MADE })
        };
        match route {
            talk::PICTURES => {
                let get: Get = serde_json::from_str(body).unwrap();
                assert_eq!(get.id, set::MADE);
                piece(&kept.iter().flat_map(|k| k.0.to_le_bytes()).collect::<Vec<u8>>(), get.at)
            }
            talk::PICTURE_GET => {
                let get: Get = serde_json::from_str(body).unwrap();
                piece(&kept.iter().find(|k| k.0 == get.id as u64).unwrap().1, get.at)
            }
            talk::PUT => {
                let put: Put = serde_json::from_str(body).unwrap();
                if put.at == 0 {
                    up.clear();
                }
                up.extend(base64::decode(&put.data).unwrap());
                let What::Picture { key, made } = put.what else { panic!() };
                assert_eq!(made, set::MADE);
                let whole = up.len() == put.of;
                if whole {
                    kept.push((key, up.clone()));
                }
                super::super::calls::json(&Stored { at: up.len(), id: whole.then_some(key as i64) })
            }
            r => panic!("{r}"),
        }
    };
    let mut talks = |t: &mut Trial, calls: &mut Calls, until: &mut dyn FnMut(&mut Trial) -> bool| {
        let start = Instant::now();
        while !until(t) {
            assert!(start.elapsed().as_secs() < 30, "{:?}", t.s.share);
            t.now += 16;
            t.s.hear(&mut t.d);
            t.s.share(t.now, calls);
            for c in calls.take() {
                let body = serve(&c.route, &c.body);
                if let Some((then, got)) = calls.answer(c.number, true, &body, t.now) {
                    assert!(t.s.got(t.now, &then, &got), "{then:?}");
                }
            }
            std::thread::sleep(Duration::from_micros(200));
        }
    };
    // Ana has twelve, which nobody else has.
    let (ana, zoe) = (folder("ana"), folder("zoe"));
    let mut a = Trial::new(&ana, &but);
    a.start();
    a.run();
    a.s.have.retain(|k| but.contains(k));
    talks(&mut a, &mut Calls::default(), &mut |t| but.iter().all(|k| t.s.share.there.contains(k)));
    // Zoé opens the editor: nothing is said to be missing before the server said what it has.
    let mut z = Trial::new(&zoe, &[]);
    z.s = Studio { dir: Some(zoe.clone()), ..Studio::default() };
    z.s.open(&mut z.d);
    z.s.ask(vec![but[5]], &mut z.d);
    let mut calls = Calls::default();
    let mut said = String::new();
    talks(&mut z, &mut calls, &mut |t| {
        said += &t.told();
        t.s.have.len() == but.len()
    });
    let first = said.find("\"push\":\"studio\"").unwrap();
    assert!(said[first..].starts_with(&format!("\"push\":\"studio\",\"on\":false,\"done\":{}", but.len())), "{said:.200}");
    assert!(said.contains(&format!("{{\"key\":\"{:016x}\",\"picture\":\"data:image/jpeg", but[5])));
    for k in &but {
        let name = format!("{k:016x}.jpg");
        assert_eq!(std::fs::read(ana.join(&name)).unwrap(), std::fs::read(zoe.join(&name)).unwrap());
    }
    // A server that knows nothing of it, or refuses: said as missing, and asked again later only.
    let mut o = Trial::new(&zoe, &[]);
    o.s = Studio { dir: Some(zoe.clone()), listed: true, album: Album::open(zoe.clone()), ..Studio::default() };
    assert!(o.s.got(5, &For::Pictures, &Err("route inconnue".into())));
    o.s.share(20, &mut calls);
    assert!(calls.take().is_empty() && o.s.share.settled);
    assert!(!o.s.got(5, &For::Hello, &Ok(Got::Kept(1))), "not for this");
    for dir in [ana, zoe] {
        std::fs::remove_dir_all(dir).unwrap();
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

/// How far a ray from the camera goes to the set, and whether it comes on a face's front.
fn wall(part: &seventh_house::shape::Part, way: [f32; 3]) -> Option<(f32, bool)> {
    let less = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| a[k] - b[k]) };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let hit = |f: &[u32; 3]| {
        let [a, b, c] = f.map(|i| part.corners[i as usize].at);
        let (u, v) = (less(b, a), less(c, a));
        let h = cross(way, v);
        let det = dot(u, h);
        let s = a.map(|x| -x);
        let q = cross(s, u);
        let (x, y, t) = (dot(s, h) / det, dot(way, q) / det, dot(v, q) / det);
        // Clockwise for who sees it, as `shape` has them.
        (t > 0.0 && x >= -1e-4 && y >= -1e-4 && x + y <= 1.0002).then_some((t, dot(cross(v, u), way) < 0.0))
    };
    part.faces.iter().filter_map(hit).min_by(|a, b| a.0.total_cmp(&b.0))
}

#[test]
fn the_set_is_closed_and_shows_its_face_whichever_way_one_looks() {
    for class in 0..=ALONE {
        let part = set::around(set::deep(class));
        for i in 0..400 {
            let (a, z) = (i as f32 * 0.61, (i as f32 / 200.0 - 1.0) * 0.99);
            let r = (1.0 - z * z).sqrt();
            let (far, front) = wall(&part, [a.cos() * r, a.sin() * r, z]).unwrap_or_else(|| panic!("a hole in {class}"));
            assert!(front && far > 1.0 && far < 130.0, "{class}: {far} {front}");
        }
        for c in &part.corners {
            assert!(c.uv.iter().all(|v| v.abs() < 1.0) && c.at[2] + AT[2] < VOID[2] - 5.0, "under the interior: {:?}", c.at);
        }
    }
}

/// The objects of a class in one picture as boxes, drawn by casting rays.
fn picture(items: &[(seventh_house::plan::Item, Bounds)], aspect: f32, object: [u8; 3]) -> Vec<u8> {
    let f = set::frame(aspect);
    let (w, h) = ((f.width * 400.0) as usize, ((f.bottom - f.top) * 400.0) as usize);
    let shot = set::shot([0.0; 3]);
    let (s, c) = shot.pitch.to_radians().sin_cos();
    let half = (seventh_house::edit::FOV * 0.5).to_radians().tan();
    let mut raw = [w as u32, h as u32].map(u32::to_le_bytes).concat();
    for i in 0..w * h {
        let x = ((i % w) as f32 + 0.5) / w as f32 * f.width - f.width * 0.5;
        let y = 0.5 - (f.top + ((i / w) as f32 + 0.5) / h as f32 * (f.bottom - f.top));
        let (x, y) = (x * 2.0 * half, y * 2.0 * half);
        let way = [x, c - s * y, s + c * y];
        let on = items.iter().any(|(item, b)| {
            let (s, c) = (-item.turn as f32).to_radians().sin_cos();
            let back = |v: [f32; 3]| [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]];
            let (from, way) = (back(item.at.map(|v| -v as f32 / 100.0)), back(way));
            let (mut near, mut far) = (0.0f32, f32::MAX);
            for k in 0..3 {
                let (a, b) = ((b.0[k] - from[k]) / way[k], (b.1[k] - from[k]) / way[k]);
                (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
            }
            near < far
        });
        // A warm light on the backdrop, dark things in front.
        raw.extend(if on { object } else { [150, 140, 120] });
    }
    raw
}

#[test]
fn each_object_fills_its_photo_alone_and_the_backdrop_is_the_same_grey() {
    // One picture of each size, and some of them for other screens.
    let some = [(WIDE, 0), (WIDE, 1), (WIDE, 2), (1.6, 0), (21.0 / 9.0, 1), (4.0 / 3.0, 2)];
    std::thread::scope(|s| some.map(|(aspect, first)| s.spawn(move || photograph(aspect, first))).map(|t| t.join().unwrap()));
}

fn photograph(aspect: f32, first: usize) {
    let mut classes: BTreeMap<usize, Vec<(u64, Bounds)>> = BTreeMap::new();
    for o in catalogue::games() {
        let b = set::guess(o);
        classes.entry(set::class(&b)).or_default().push((o.key, b));
    }
    classes.insert(ALONE, vec![(1, ([-6.0, -1.0, 0.0], [6.0, 1.0, 2.0]))]);
    for (class, all) in classes.into_iter().skip(first).step_by(if aspect == WIDE { 3 } else { 5 }) {
        let sheet = &all[..all.len().min(set::holds(class, aspect))];
        let stands: Vec<_> = sheet.iter().enumerate().map(|(i, (k, b))| set::stand(class, i, *k, b, aspect)).collect();
        let items: Vec<_> = stands.iter().zip(sheet).map(|(s, o)| (s.0, o.1)).collect();
        let cuts: Vec<Cut> = stands.iter().map(|s| s.1).collect();
        // The last one did not come.
        let short = if items.len() > 4 { items.len() - 1 } else { items.len() };
        let raw = picture(&items[..short], aspect, [30, 25, 20]);
        let photos = set::cut_all(&raw, set::frame(aspect), &cuts, true).unwrap().photos;
        for (i, photo) in photos.iter().enumerate() {
            let Seen::Photo(photo) = &photo.1 else {
                assert!(i >= short, "class {class}: {:?} is not seen", catalogue::find(sheet[i].0));
                continue;
            };
            assert!(i < short, "class {class}: something of another is seen");
            let near = |p: &[u8], c: [i32; 3]| (0..3).all(|k| (i32::from(p[k]) - c[k]).abs() < 9);
            let dark = |p: &[u8]| p[1] < 70;
            assert!([0, SIDE - 1, SIDE * (SIDE - 1), SIDE * SIDE - 1].iter().all(|at| near(&photo[at * 3..], [118, 122, 128])));
            let (mut low, mut high) = ([SIDE; 2], [0; 2]);
            for at in (0..SIDE * SIDE).filter(|at| dark(&photo[at * 3..])) {
                for (k, v) in [at % SIDE, at / SIDE].into_iter().enumerate() {
                    (low[k], high[k]) = (low[k].min(v), high[k].max(v));
                }
            }
            let (wide, high_) = (high[0] + 1 - low[0], high[1] + 1 - low[1]);
            let most = wide.max(high_) as f32 / SIDE as f32;
            let off = |k: usize| (low[k] + high[k]).abs_diff(SIDE - 1);
            let name = catalogue::find(sheet[i].0).map(|o| o.model);
            assert!((0.78..0.92).contains(&most) && off(0) < 14 && off(1) < 14, "{name:?} in {class}: {most}, {low:?} {high:?}");
        }
    }
}

#[test]
fn every_lamp_is_in_the_set_and_no_cell_is_in_the_dark() {
    for class in 0..=CLASSES {
        for n in [1, 14, 27] {
            let n = n.min(set::holds(class, WIDE));
            let lamps = set::lamps(class, n, WIDE, 1.0);
            assert!(lamps.len() % n == 0 && lamps.len() <= seventh_house::plan::MOST_LIGHTS);
            let part = set::around(set::deep(class));
            let bounds = ([-0.05; 3], [0.05; 3]);
            let mut lit: Vec<f32> = Vec::new();
            for i in 0..n {
                let at = set::stand(class, i, 1, &bounds, WIDE).0.at.map(|v| v as f32 / 100.0);
                let give = |l: &seventh_house::plan::Light| {
                    let d: f32 = (0..3).map(|k| (l.at[k] as f32 / 100.0 - at[k]).powi(2)).sum();
                    assert!(l.reach as f32 / 100.0 > lamps.len().min(2) as f32 * 0.5);
                    f32::from(l.power) / d
                };
                lit.push(lamps.iter().map(give).sum());
                let l = lamps[i * lamps.len() / n].at.map(|v| v as f32 / 100.0);
                assert!(wall(&part, l).is_some_and(|(far, _)| far > 1.02), "class {class}: a lamp is behind the wall");
            }
            let (least, most) = (lit.iter().fold(f32::MAX, |m, v| m.min(*v)), lit.iter().fold(0.0f32, |m, v| m.max(*v)));
            assert!(least > most * 0.3, "class {class}, {n}: {least} to {most}");
            // The large ones too, which one lamp each would leave to the title's exposure.
            assert!(most * 0.2 > 1.5, "class {class}, {n}: {most}");
            let less: f32 = set::lamps(class, n, WIDE, 0.4).iter().map(|l| f32::from(l.power)).sum();
            let all: f32 = lamps.iter().map(|l| f32::from(l.power)).sum();
            // There, there are no more lamps to have: too little light is not too much.
            let all_there_are = lamps.len() + n > seventh_house::plan::MOST_LIGHTS;
            assert!(less < all * 0.7 || all_there_are, "class {class}, {n}: {less} of {all}");
        }
    }
}

#[test]
fn our_own_furniture_has_its_pictures_drawn_without_the_game_or_a_photo() {
    let _one = alone();
    let dir = folder("ours");
    let mut t = Trial::new(&dir, &[]);
    let ours: Vec<u64> = catalogue::all().iter().map(|o| o.key).filter(|k| seventh_house::made::is_ours(*k)).collect();
    t.s.ask(ours.clone(), &mut t.d);
    let (start, mut told) = (Instant::now(), String::new());
    while told.matches("data:image/jpeg;base64,").count() < ours.len() {
        t.s.hear(&mut t.d);
        told.push_str(&t.told());
        assert!(start.elapsed().as_secs() < 60, "{} of {}", told.matches("data:image").count(), ours.len());
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!t.s.is_on() && t.g.placed.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
