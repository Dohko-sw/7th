use super::super::tests::{folder, leaves};
use super::*;
use crate::house::scene::tests::fake;
use crate::remotes::fake::FakeGame;
use seventh_house::catalogue;
use std::path::Path;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

const SCREEN: f32 = 16.0 / 9.0;
const PISTOL: Good = Good::Weapon(0x5875_B5DC);

fn alone() -> MutexGuard<'static, ()> {
    let one = crate::homes::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    STOP.store(false, Ordering::Relaxed);
    one
}

struct Trial {
    c: Goods,
    scene: Scene,
    g: FakeGame,
    now: u64,
    before: usize,
}

impl Trial {
    fn new(dir: &Path, but: &[Good]) -> Trial {
        leaves(1);
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([JASON, LUCIA, 0x5875_B5DC]);
        g.loaded_models.extend(ARTICLES.iter().map(|a| catalogue::key(a.1)));
        g.making_takes = 2;
        let before = g.existing.len();
        Trial { c: Goods::pretend(dir.to_path_buf(), but), scene: fake().0, g, now: 1_000, before }
    }

    fn frame(&mut self) -> Option<String> {
        self.now += 16;
        self.c.hear(&mut self.g);
        // The album takes no time of the game's.
        while self.c.out > 0 {
            std::thread::sleep(Duration::from_micros(200));
            self.c.hear(&mut self.g);
        }
        self.scene.tick(self.now, &mut self.g);
        self.c.frame(&mut self.g, self.now, SCREEN, &mut self.scene)
    }

    fn run(&mut self, sort: Sort) -> (String, u64) {
        assert!(self.c.want(self.now, sort), "there is something to do");
        let (start, from) = (Instant::now(), self.now);
        loop {
            if let Some(said) = self.frame() {
                self.end();
                return (said, self.now - from);
            }
            assert!(start.elapsed().as_secs() < 60, "it does not end: {:?}", self.c.run.as_ref().map(|r| &r.step));
            if !matches!(self.scene.state(), State::Ready) {
                std::thread::sleep(Duration::from_micros(200));
            }
        }
    }

    /// Nothing of it stays.
    fn end(&mut self) {
        self.c.off(&mut self.g);
        // The walls go with the interior.
        self.scene.clear();
        for _ in 0..8 {
            self.now += 16;
            self.scene.tick(self.now, &mut self.g);
            self.c.hear(&mut self.g);
        }
        assert_eq!(self.g.existing.len(), self.before, "{:?} {:?} {:?}", self.g.existing, self.c.maker, self.c.figure);
        assert!(!crate::homes::is_shooting() && !keys(b"W"));
    }
}

fn is_photo(dir: &Path, good: Good, kind: &str) -> bool {
    dir.join(format!("{:016x}.{kind}", good.key())).is_file()
}

#[test]
fn the_weapons_and_the_articles_are_photographed_and_what_the_game_lacks_is_kept_in_mind() {
    let _one = alone();
    let dir = folder("goods");
    let but = [PISTOL, Good::Article(9), Good::Article(0)];
    let mut t = Trial::new(&dir, &but);
    let water = catalogue::key(ARTICLES[0].1);
    t.g.loaded_models.remove(&water);
    t.g.unknown_models.insert(water);
    t.c.count(true);
    let of = Sort::Things.all().len();
    assert_eq!((left(Sort::Things), left(Sort::Clothes)), (Some((of - 3, of)), None));
    let (said, ms) = t.run(Sort::Things);
    assert!(said.contains("sont prises"), "{said}");
    assert!(ms < 60_000, "{ms} ms");
    assert!(is_photo(&dir, but[0], "jpg") && is_photo(&dir, but[1], "jpg") && is_photo(&dir, but[2], "none"));
    t.c.count(true);
    assert!(left(Sort::Things).is_none() && !t.c.want(t.now, Sort::Things), "nothing is taken twice");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_clothes_are_photographed_on_someone_and_go_on_where_they_were_stopped() {
    let _one = alone();
    let dir = folder("clothes");
    let of = |slot: u8, man: bool, n: usize| wardrobe::pieces(slot, man).filter(move |p| p.man == Some(man)).take(n).map(|p| Good::Piece(p.item)).collect::<Vec<_>>();
    let but = [of(HAT, true, 3), of(SHOES, true, 1), of(BAG, false, 1)].concat();
    let mut t = Trial::new(&dir, &but);
    for g in &but {
        let Good::Piece(item) = *g else { continue };
        t.g.wearable.insert(item, crate::dress::category_of(wardrobe::piece(item).unwrap().slot));
    }
    // One that is no use on anyone.
    let Good::Piece(odd) = but[1] else { unreachable!() };
    t.g.wearable.remove(&odd);
    // Of what covers the woman, only the second goes on.
    t.g.wearable.insert(TANKS[1], crate::dress::category_of(TOP));
    assert!(t.c.want(t.now, Sort::Clothes));
    let start = Instant::now();
    while !but.iter().any(|g| t.c.have.contains(&g.key())) {
        let said = t.frame();
        assert!(said.is_none() && start.elapsed().as_secs() < 60, "{said:?} {:?}", t.c.run.as_ref().map(|r| &r.step));
        if !matches!(t.scene.state(), State::Ready) {
            std::thread::sleep(Duration::from_micros(200));
        }
    }
    assert!(crate::homes::is_shooting() && keys(&[super::super::ESCAPE]));
    let said = t.frame().unwrap();
    assert!(said.contains("arrêtées") && said.contains("Relance"), "{said}");
    t.end();
    let (said, ms) = t.run(Sort::Clothes);
    assert!(said.contains("sont prises"), "{said}");
    assert!(ms < 40_000, "{ms} ms");
    let is: Vec<&str> = but.iter().map(|g| if is_photo(&dir, *g, "jpg") { "jpg" } else if is_photo(&dir, *g, "none") { "none" } else { "" }).collect();
    assert_eq!(is, ["jpg", "none", "jpg", "jpg", "jpg"]);
    assert!(t.c.other);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_card_gets_its_photo_from_this_machine_and_what_one_went_past_is_not_waited_for() {
    let _one = alone();
    let dir = folder("cards");
    std::fs::create_dir_all(&dir).unwrap();
    let mut t = Trial::new(&dir, &[]);
    let (seen, bad) = (Good::Article(12).key(), Good::Article(13).key());
    let photo = crate::homes::jpeg::encode(&vec![200; room::WIDE * room::TALL * 3], room::WIDE, room::TALL, 80).unwrap();
    std::fs::write(dir.join(format!("{seen:016x}.jpg")), photo).unwrap();
    std::fs::write(dir.join(format!("{bad:016x}.jpg")), b"\xFF\xD8 not one").unwrap();
    ask(seen);
    ask(bad);
    let start = Instant::now();
    while !larp_ui::pictures::has(seen) || !t.c.showing.is_empty() {
        t.c.hear(&mut t.g);
        assert!(start.elapsed().as_secs() < 10);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!larp_ui::pictures::has(bad) && !t.c.have.contains(&bad), "the server's is wanted then");
    let _ = std::fs::remove_dir_all(&dir);
    // Two clothes nobody has here: only the ones on the screen now are asked of the server.
    let far: Vec<u64> = goods::pieces().take(2).map(Good::key).collect();
    far.iter().for_each(|k| _ = t.c.have.remove(k));
    ask(far[0]);
    t.c.hear(&mut t.g);
    ask(far[1]);
    t.c.hear(&mut t.g);
    assert_eq!(t.c.wanted.iter().copied().collect::<Vec<_>>(), [far[1]]);
}

#[test]
fn what_is_held_up_fills_its_photo_and_its_picture_is_whole() {
    for (low, high) in [([-0.1, -0.02, -0.07], [0.1, 0.02, 0.07]), ([-0.6, -0.05, -0.12], [0.6, 0.05, 0.12]), ([-0.03, -0.03, -0.12], [0.03, 0.03, 0.12])] {
        let s = room::held_up(1, &(low, high), &[], SCREEN);
        let shot = s.shot([0.0; 3]);
        assert!(shot.pos[1] < -0.29 && shot.pos[0].abs() < 0.01 && shot.yaw.abs() < 0.01 && shot.pitch == 0.0, "{shot:?}");
    }
    for slot in [HAIR, HAT, GLASSES, TOP, BOTTOM, SHOES, WATCH, BAG, DRESS] {
        let shot = room::held_up(1, &on_body(slot), &BODY, SCREEN).shot([0.0; 3]);
        assert!((0.3..4.0).contains(&-shot.pos[1]) && STANDS_M + shot.pos[2] > 0.05, "{slot}: {shot:?}");
    }
}

#[test]
fn nobody_is_photographed_with_nothing_on() {
    let has = |item: u32, slot: u8| wardrobe::piece(item).is_some_and(|p| p.slot == slot && p.fits(false));
    assert!(TANKS.iter().all(|&i| has(i, TOP)));
    for good in seventh_proto::goods::pieces() {
        let Good::Piece(item) = good else { unreachable!() };
        for other in [false, true] {
            let (look, slot) = wearing(item, other).unwrap();
            assert_eq!(look.worn[slot as usize].map(|w| w.item), Some(item));
            let on = |s: u8| look.worn[s as usize].is_some_and(|w| w.item != 0);
            assert!(look.man || slot == DRESS || on(UNDERWEAR) && (on(TOP) || on(SHIRT)), "{item:08x}");
            // Without what covers her, there is no photo of an open piece.
            assert_eq!(is_covered(&look, slot, |s| s == UNDERWEAR), look.man || !matches!(slot, TOP | SHIRT));
            assert_eq!(is_covered(&look, slot, |s| matches!(s, UNDERWEAR | TOP)), look.man || slot == DRESS);
        }
    }
}
