use std::sync::Arc;

use super::*;
use crate::bag::Bag as Pocket;
use crate::net::Shared;
use crate::remotes::fake::FakeGame;
use seventh_house::loot::Bag;

const JEWEL: u32 = 0xABCD_EF01;

/// The key and the ring as they are in the middle of some work, or what just went in the bag.
pub(crate) fn pose_hand(text: Option<&'static str>, part: f32, good: bool) {
    let mut h = hand();
    *h = Hand { text, key: b'E', part, ..Hand::default() };
    if good {
        h.say("+ 4 Billets marqués, + 1 Bijoux", true, 0);
        h.bag = Some((12_300, 30_000));
    } else {
        h.say(rob::NO_BAG, false, 0);
    }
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

fn kit(bag: Option<Bag>, tools: &[(Tool, u32)]) -> Arc<Kit> {
    Arc::new(Kit { bag, load: Load::default(), tools: tools.to_vec() })
}

impl Run {
    fn new(bag: Option<Bag>, tools: &[(Tool, u32)]) -> Run {
        *hand() = Hand::default();
        let mut g = FakeGame::in_world();
        g.ground = Some(9.0);
        g.bag = Some(Pocket { sacks: 1, ..Pocket::default() });
        let net = Shared { kit: kit(bag, tools), ..Shared::new("Ana") };
        Run { g, r: Rob::default(), net, theft: Theft::default(), cars: Cars::default(), deeds: Deeds::default(), now: 10_000, asked: vec![], held: false, dead: false, me: [0.5, 0.0, 10.0] }
    }

    fn pass(&mut self, ms: u64) {
        for _ in 0..ms / 20 {
            self.now += 20;
            hand().act(self.held, b'E', true);
            let mut out = vec![];
            let ped = self.g.player.unwrap();
            let dead = self.dead;
            let mut a = Around { theft: &mut self.theft, cars: &self.cars, deeds: &mut self.deeds };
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

    /// The game puts something in its bag, or more of it.
    fn gives(&mut self, item: u32, n: i64) {
        let loot = &mut self.g.bag.as_mut().unwrap().loot;
        match loot.iter_mut().find(|l| l.0 == item) {
            Some(l) => l.1 += n,
            None => loot.push((item, n)),
        }
    }

    fn has(&self) -> Vec<(u32, i64)> {
        self.g.bag.as_ref().unwrap().loot.clone()
    }

    fn with_car(tool: Tool) -> Run {
        let mut r = Run::new(None, &[(tool, 5)]);
        r.g.street = vec![crowd::Near { handle: CAR, pos: [0.0, 0.0, 10.0], heading: 0.0, ..crate::street::tests::a_car() }];
        r.g.locks.insert(CAR, 2);
        r.me = if tool == Tool::Crowbar { [0.0, -3.0, 10.0] } else { [-3.5, 0.0, 10.0] };
        r
    }
}

const CAR: Entity = [7, 0];

#[test]
fn without_a_bag_what_the_game_gives_is_taken_back() {
    let mut r = Run::new(None, &[]);
    r.pass(1_000);
    assert_eq!(hand().note(r.now), None);
    r.gives(JEWEL, 2);
    r.pass(400);
    assert!(r.has().is_empty() && r.asked.is_empty());
    assert_eq!(hand().note(r.now), Some((rob::NO_BAG, false)));
}

#[test]
fn with_a_bag_it_goes_in_it_once_and_out_of_the_games() {
    let mut r = Run::new(Some(Bag::Sport), &[]);
    r.gives(JEWEL, 2);
    r.pass(400);
    assert_eq!(r.routes(), [rob::TAKE]);
    assert_eq!(serde_json::from_str::<Take>(&r.asked[0].body).unwrap().items, [(JEWEL, 2)]);
    // Some more comes before the answer: it is not lost, nor counted twice.
    r.gives(JEWEL, 1);
    r.says(true, r#"{"load":{"jewel":2},"opened":false}"#);
    r.pass(60);
    assert_eq!((r.has(), hand().note(r.now)), (vec![(JEWEL, 1)], Some((format!("+ 2 {}", Loot::Jewel.info().name).as_str(), true))));
    r.pass(400);
    assert_eq!(serde_json::from_str::<Take>(&r.asked[1].body).unwrap().items, [(JEWEL, 1)]);
    r.says(false, "rob: Cet endroit vient d'être braqué, reviens plus tard");
    r.pass(3_000);
    assert!(r.has().is_empty() && r.asked.len() == 2);
    assert!(hand().note(r.now).unwrap().0.contains("braqué"));
}

#[test]
fn a_full_bag_is_said_and_asks_nothing() {
    let mut r = Run::new(Some(Bag::Small), &[]);
    r.net.kit = Arc::new(Kit { bag: Some(Bag::Small), load: Load([(Loot::Bills, 15)].into()), tools: vec![] });
    r.gives(JEWEL, 1);
    r.pass(400);
    assert!(r.asked.is_empty() && r.has().is_empty());
    assert_eq!(hand().note(r.now), Some((rob::FULL, false)));
}

#[test]
fn a_server_that_does_not_know_of_it_or_says_nothing_loses_nothing() {
    let mut r = Run::new(Some(Bag::Sport), &[]);
    r.gives(JEWEL, 1);
    r.pass(400);
    r.says(false, "unknown route");
    r.pass(30_000);
    assert_eq!((r.has(), r.asked.len()), (vec![(JEWEL, 1)], 1));
    r.pass(OLD_MS);
    assert_eq!(r.asked.len(), 2);
}

#[test]
fn what_the_game_does_not_let_go_of_is_not_asked_for_again_and_again() {
    let mut r = Run::new(None, &[]);
    r.g.nothing_comes = true;
    r.gives(JEWEL, 1);
    r.pass(60_000);
    assert_eq!(r.has(), [(JEWEL, 1)]);
    assert_eq!(r.r.loots.goes[&JEWEL].tries, OUT_TRIES);
}

#[test]
fn its_empty_bag_comes_off_in_the_end() {
    let mut r = Run::new(Some(Bag::Sport), &[]);
    r.pass(EMPTY_MS - 1_000);
    assert_eq!(r.g.bag.as_ref().unwrap().sacks, 1);
    r.pass(2_000);
    assert_eq!(r.g.bag.as_ref().unwrap().sacks, 0);
}

#[test]
fn work_ends_when_one_lets_go_walks_away_or_is_hurt() {
    for how in 0..4 {
        let mut r = Run::with_car(Tool::Crowbar);
        r.g.health.insert(r.g.player.unwrap(), (200, 200));
        r.pass(200);
        r.held = true;
        r.pass(100);
        r.says(true, "{}");
        r.pass(2_000);
        assert!(hand().part > 0.1);
        match how {
            0 => r.held = false,
            1 => r.me[0] += 1.4,
            2 => _ = r.g.health.insert(r.g.player.unwrap(), (180, 200)),
            _ => r.dead = true,
        }
        r.pass(8_000);
        assert_eq!((r.routes(), hand().part), (vec![rob::BEGIN], 0.0), "{how}");
    }
}

#[test]
fn a_refusal_is_said_and_waits_for_the_key_to_be_let_go() {
    let mut r = Run::with_car(Tool::KeyCloner);
    r.pass(200);
    r.held = true;
    r.pass(100);
    r.says(false, "rob: Ce véhicule est à quelqu'un");
    r.pass(1_000);
    assert_eq!(r.asked.len(), 1);
    assert_eq!(hand().note(r.now), Some(("Ce véhicule est à quelqu'un", false)));
    r.held = false;
    r.pass(100);
    r.held = true;
    r.pass(100);
    assert_eq!(r.asked.len(), 2);
}

#[test]
fn a_locked_street_car_is_opened_with_the_tool_for_it() {
    for (tool, boot) in [(Tool::Crowbar, true), (Tool::KeyCloner, false)] {
        let mut r = Run::with_car(tool);
        r.pass(200);
        r.held = true;
        r.pass(100);
        let work: Work = serde_json::from_str(&r.asked[0].body).unwrap();
        assert_eq!(work, if boot { Work::Boot { net: 0 } } else { Work::Car { net: 0 } });
        r.says(true, "{}");
        r.pass(tool.work_ms() + 200);
        assert_eq!((r.asked.len(), r.g.locks[&CAR]), (2, 2), "not before the server says so");
        r.says(true, r#"{"load":{},"opened":true}"#);
        r.pass(300);
        assert_eq!((r.g.locks[&CAR], r.asked.len()), (1, 2));
        assert!(hand().text.is_none());
    }
}

#[test]
fn without_a_bag_nothing_of_a_jeweller_can_be_broken_or_taken() {
    let [x, y, z] = rob::JEWELLERS[3];
    let mut r = Run::new(None, &[]);
    r.me = [x + 20.0, y, z];
    r.pass(400);
    assert!(!r.g.hands_off && hand().note(r.now).is_none(), "in the street in front of it");
    r.g.facts.inside = true;
    r.pass(400);
    assert!(r.g.hands_off, "before anything is broken");
    assert_eq!(hand().note(r.now), Some((rob::NO_BAG, false)));
    r.pass(5_000);
    assert_eq!(hand().note(r.now), None, "said once");
    r.held = true;
    r.pass(100);
    assert_eq!(hand().note(r.now), Some((rob::NO_BAG, false)), "and when the key is pressed");
    // A bag bought meanwhile, then full, then emptied.
    for (bills, off) in [(0, false), (15, true), (14, false)] {
        r.net.kit = Arc::new(Kit { bag: Some(Bag::Small), load: Load([(Loot::Bills, bills)].into()), tools: vec![] });
        r.pass(400);
        assert_eq!(r.g.hands_off, off, "{bills}");
    }
    r.net.kit = kit(None, &[]);
    r.pass(400);
    assert!(r.g.hands_off);
    (r.me, r.g.facts.inside) = ([x + 90.0, y, z], false);
    r.pass(400);
    assert!(!r.g.hands_off, "given back on leaving");
}
