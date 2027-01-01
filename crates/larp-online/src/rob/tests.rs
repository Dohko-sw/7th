use super::*;
use crate::net::Shared;
use crate::remotes::fake::FakeGame;
use seventh_house::loot::Bag;
use seventh_house::rob::Spot;

/// The key and the ring as they are in the middle of some work.
pub(crate) fn pose_hand(text: &'static str, part: f32, heat: Option<f32>, stuck: bool) {
    let mut h = hand();
    *h = Hand { text: Some(text), key: b'E', part, heat, stuck, bag: Some((12_300, 30_000)), ..Hand::default() };
    h.say("+ 4 Billets marqués", true, 0);
}

struct Run {
    g: FakeGame,
    r: Rob,
    net: Shared,
    theft: Theft,
    cars: Cars,
    deeds: Deeds,
    now: u64,
    asked: Vec<Call>,
    held: bool,
    dead: bool,
    me: [f32; 3],
}

const AT: [f32; 4] = [0.0, 0.0, 9.0, 0.0];

fn scene(what: What, left: Option<Load>) -> Scene {
    let bank = rob::places().find(|p| p.large).unwrap();
    Scene { place: bank.id, spots: vec![Spot { what, at: AT }], left: vec![left], had: vec![0], closed: false, doors: vec![], measure: false }
}

fn kit(tools: &[(Tool, u32)]) -> Arc<Kit> {
    Arc::new(Kit { bag: Some(Bag::Sport), load: Load::default(), tools: tools.to_vec() })
}

impl Run {
    fn new(s: Scene) -> Run {
        *hand() = Hand::default();
        let mut g = FakeGame::in_world();
        g.ground = Some(9.0);
        let net = Shared { rob: Some(Arc::new(s)), kit: kit(&[]), ..Shared::new("Ana") };
        Run { g, r: Rob::default(), net, theft: Theft::default(), cars: Cars::default(), deeds: Deeds::default(), now: 10_000, asked: vec![], held: false, dead: false, me: [0.5, 0.0, 10.0] }
    }

    fn pass(&mut self, ms: u64) {
        for _ in 0..ms / 20 {
            self.now += 20;
            hand().act(self.held, b'E', true);
            let mut out = vec![];
            let ped = self.g.player.unwrap();
            let dead = self.dead;
            let mut a = Around { theft: &mut self.theft, cars: &self.cars, deeds: &mut self.deeds, counter: &|_, _| None };
            self.r.step(&mut self.g, self.now, ped, self.me, dead, &self.net, &mut a, &mut out);
            self.asked.extend(out.into_iter().filter_map(|o| if let Outgoing::Call(c) = o { Some(c) } else { None }));
        }
    }

    fn says(&mut self, ok: bool, body: &str) {
        let number = self.asked.last().unwrap().number;
        hear(&mut self.net, &Says { number, ok, body: body.into() });
    }

    fn routes(&self) -> Vec<&str> {
        self.asked.iter().map(|c| c.route.as_str()).collect()
    }
}

#[test]
fn a_case_is_broken_and_emptied_with_the_key_held() {
    let mut r = Run::new(scene(What::Case, None));
    r.held = true;
    r.pass(400);
    assert!(r.asked.is_empty(), "the key was down before there was anything");
    r.held = false;
    r.pass(100);
    assert_eq!(hand().text, Some("Maintenir pour briser la vitrine"));
    r.held = true;
    r.pass(100);
    assert_eq!(r.routes(), [rob::BEGIN]);
    r.says(true, "{}");
    r.pass(600);
    assert!(r.asked.len() == 1 && hand().part > 0.5);
    r.pass(400);
    assert_eq!(r.routes(), [rob::BEGIN, rob::END]);
    assert_eq!(serde_json::from_str::<Work>(&r.asked[1].body).unwrap(), Work::Spot { place: r.net.rob.as_ref().unwrap().place, spot: 0 });
    // Open, and what was in it: one goes on without letting go.
    let load = Load([(Loot::Watch, 2)].into());
    r.net.rob = Some(Arc::new(scene(What::Case, Some(load.clone()))));
    r.says(true, r#"{"load":{},"opened":true}"#);
    r.pass(200);
    assert_eq!((r.routes(), hand().text), (vec![rob::BEGIN, rob::END, rob::BEGIN], Some("Maintenir pour prendre le butin")));
    r.says(true, "{}");
    r.pass(rob::HANDFUL_MS + 100);
    r.net.rob = Some(Arc::new(scene(What::Case, Some(Load::default()))));
    r.says(true, &serde_json::to_string(&Did { load, opened: false }).unwrap());
    r.pass(300);
    assert_eq!((r.asked.len(), hand().text), (4, None), "empty");
    assert_eq!(hand().note(r.now), Some(("+ 2 Montre de luxe", true)));
}

#[test]
fn work_ends_when_one_lets_go_walks_away_or_is_hurt() {
    for how in 0..4 {
        let mut r = Run::new(scene(What::Till, None));
        r.net.kit = kit(&[(Tool::Crowbar, 3)]);
        r.g.health.insert(r.g.player.unwrap(), (200, 200));
        r.pass(200);
        r.held = true;
        r.pass(100);
        r.says(true, "{}");
        r.pass(3_000);
        assert!(hand().part > 0.4);
        match how {
            0 => r.held = false,
            1 => r.me = [1.4, 1.0, 10.0],
            2 => _ = r.g.health.insert(r.g.player.unwrap(), (180, 200)),
            _ => r.dead = true,
        }
        r.pass(8_000);
        assert_eq!((r.routes(), hand().part), (vec![rob::BEGIN], 0.0), "{how}");
    }
}

#[test]
fn a_refusal_is_said_and_waits_for_the_key_to_be_let_go() {
    let mut r = Run::new(scene(What::Vault, None));
    r.pass(200);
    r.held = true;
    r.pass(100);
    r.says(false, "rob: Il te faut une perceuse à coffre");
    r.pass(1_000);
    assert_eq!(r.asked.len(), 1);
    assert_eq!(hand().note(r.now), Some(("Il te faut une perceuse à coffre", false)));
    r.held = false;
    r.pass(100);
    r.held = true;
    r.pass(100);
    assert_eq!(r.asked.len(), 2);
}

#[test]
fn a_full_bag_is_said_at_once() {
    let mut r = Run::new(scene(What::Till, Some(Load([(Loot::Bills, 5)].into()))));
    r.net.kit = Arc::new(Kit { bag: Some(Bag::Small), load: Load([(Loot::Bills, 15)].into()), tools: vec![] });
    r.held = true;
    r.pass(500);
    let h = hand();
    assert!(r.asked.is_empty() && h.text.is_none() && h.note(r.now).unwrap().0.contains("plein"));
    assert_eq!(h.bag, Some((15_000, 15_000)));
}

/// Drilled as `hold` says, from the heat: when it is done, and how often it got stuck.
fn drill(hold: impl Fn(f32, bool) -> bool) -> (u64, u32) {
    let mut r = Run::new(scene(What::Vault, None));
    r.net.kit = kit(&[(Tool::Drill, 3)]);
    r.pass(200);
    r.held = true;
    r.pass(40);
    r.says(true, "{}");
    let (from, mut stuck, mut was) = (r.now, 0, false);
    while r.asked.len() < 2 {
        let (heat, is) = {
            let h = hand();
            (h.heat.unwrap(), h.stuck)
        };
        stuck += (is && !was) as u32;
        was = is;
        r.held = hold(heat, r.held);
        r.pass(20);
        assert!(r.now - from < 400_000 && r.asked.len() < 3, "it never ends");
    }
    (r.now - from, stuck)
}

#[test]
fn the_drill_is_quickest_kept_hot_and_stuck_when_too_hot() {
    let (best, stuck) = drill(|heat, held| if held { heat < 0.97 } else { heat < 0.05 });
    assert!(stuck == 0 && best >= What::Vault.open_ms() - 100 && best < What::Vault.open_ms() + 12_000, "{best}");
    // Held down all the time it gets there too, and slower.
    let (worst, stuck) = drill(|_, _| true);
    assert!(stuck >= 7 && worst > best + 4_000, "{worst} {stuck}");
}

#[test]
fn what_was_taken_lies_there_no_more() {
    let heap = |n| scene(What::Vault, Some(Load([(Loot::Bills, n), (Loot::Gold, 3)].into())));
    let mut r = Run::new(scene(What::Vault, None));
    let count = |r: &Run| r.r.seen(&r.g);
    r.pass(3_000);
    assert_eq!(count(&r), 1, "the safe alone");
    r.net.rob = Some(Arc::new(heap(140)));
    r.pass(6_000);
    assert_eq!(count(&r), 1 + 20 + 3);
    let made = r.g.next_handle;
    r.net.rob = Some(Arc::new(heap(63)));
    r.pass(6_000);
    assert_eq!((count(&r), r.r.show.doomed.len()), (1 + 9 + 3, 0));
    assert!(r.g.next_handle - made <= 13, "what stays is not made again, but for the row that moved");
    r.net.rob = None;
    r.pass(3_000);
    assert_eq!(count(&r), 0);
    assert!(rings::of(By::Rob).is_empty());
}

#[test]
fn a_locked_street_car_is_opened_with_the_tool_for_it() {
    let car = [7, 0];
    for (tool, me, boot) in [(Tool::Crowbar, [0.0, -3.0, 10.0], true), (Tool::KeyCloner, [-3.5, 0.0, 10.0], false)] {
        let mut r = Run::new(scene(What::Vault, None));
        r.net.rob = None;
        r.net.kit = kit(&[(tool, 5)]);
        r.g.street = vec![crowd::Near { handle: car, pos: [0.0, 0.0, 10.0], heading: 0.0, ..crate::street::tests::a_car() }];
        r.g.locks.insert(car, 2);
        r.me = me;
        r.pass(200);
        r.held = true;
        r.pass(100);
        let work: Work = serde_json::from_str(&r.asked[0].body).unwrap();
        assert_eq!(work, if boot { Work::Boot { net: 0 } } else { Work::Car { net: 0 } });
        r.says(true, "{}");
        r.pass(tool.work_ms() + 200);
        assert_eq!((r.asked.len(), r.g.locks[&car]), (2, 2), "not before the server says so");
        r.says(true, r#"{"load":{},"opened":true}"#);
        r.pass(300);
        assert_eq!((r.g.locks[&car], r.asked.len()), (1, 2));
        assert!(hand().text.is_none());
    }
}

#[test]
fn a_picked_door_is_open_for_all_who_are_there_until_the_place_is_whole() {
    let mut r = Run::new(scene(What::Till, None));
    r.me = [10.0, 0.0, 10.0];
    r.net.kit = kit(&[(Tool::SnapGun, 5)]);
    r.g.map_doors = vec![MapDoor { id: 77, at: [10.5, 0.0, 9.0], flags: MapDoor::LOCKED }];
    r.pass(1_000);
    assert_eq!(hand().text, Some("Maintenir pour crocheter la porte"));
    // Another player picked it.
    r.net.rob = Some(Arc::new(Scene { doors: vec![77], ..scene(What::Till, None) }));
    r.pass(1_000);
    assert!(hand().text.is_none() && r.r.opened.contains(&77) && !r.g.map_doors[0].is_locked());
    r.net.rob = Some(Arc::new(scene(What::Till, None)));
    r.pass(1_000);
    assert!(r.r.opened.is_empty());
}

#[test]
fn the_first_who_comes_looks_for_room_around_the_middle() {
    let bank = rob::places().find(|p| p.large).unwrap();
    let s = Scene { spots: bank.spots().iter().zip(bank.points()).map(|(&what, at)| Spot { what, at }).collect(), left: vec![None; 5], measure: true, ..scene(What::Till, None) };
    let mut r = Run::new(s);
    r.g.ground = Some(bank.at[2]);
    r.me = [bank.at[0] + 1.0, bank.at[1], bank.at[2] + 1.0];
    r.pass(8_000);
    assert_eq!(r.routes(), [rob::POINTS], "once");
    let p: Points = serde_json::from_str(&r.asked[0].body).unwrap();
    assert!(p.place == bank.id && p.at.len() == 5);
    for (i, a) in p.at.iter().enumerate() {
        assert!(flat(xyz(*a), bank.at) <= 8.1 && a[2] == bank.at[2]);
        assert!(p.at[..i].iter().all(|b| flat(xyz(*a), xyz(*b)) >= APART_M));
    }
    assert!(flat(xyz(p.at[4]), bank.at) > 7.5, "the vault is the farthest");
}
