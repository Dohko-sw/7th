//! The guards this game makes.

use super::*;
use crate::homes::guards::Around;
use crate::natives::Entity;
use crate::remotes::RemotePeds;
use crate::street::Street;
use seventh_house::guards::{kit, posts};
use seventh_house::talk::{Man, Post as Named, Site, Watch};
use seventh_proto::fight::{Hit, Kind, UNARMED};

const BASE: i64 = 9;
const DOOR: [f32; 4] = [20.0, 1.0, 10.0, 0.0];
/// On the grounds, and off them.
const ON: [f32; 3] = [25.0, 12.0, 11.0];
const OFF: [f32; 3] = [25.0, -30.0, 11.0];

struct Yard {
    g: FakeGame,
    h: Homes,
    street: Street,
    passers: RemotePeds,
    now: u64,
    at: [f32; 3],
    dead: bool,
    hits: Vec<Hit>,
    out: Vec<Outgoing>,
    calls: Vec<Call>,
}

impl Yard {
    /// The guards of the first tier, all of them this game's to make.
    fn new(foe: bool) -> Yard {
        let site = Site { zone: vec![[0.0, 0.0, 10.0], [40.0, 0.0, 10.0], [40.0, 30.0, 10.0], [0.0, 30.0, 10.0]], garage: None, exit: None, spots: vec![], doors: vec![] };
        let home = Home { id: BASE, door: DOOR, name: "Le Dépôt".into(), group: Some("Nord".into()), base: true, site: Some(site), ..super::home(Owner::Other) };
        let mut g = FakeGame::in_world();
        g.ground = Some(10.0);
        g.new_health = 200;
        g.loaded_models.extend(kit(1).models);
        let h = Homes { all: vec![home], ..Homes::default() };
        let mut y = Yard { g, h, street: Street::default(), passers: RemotePeds::default(), now: 1_000, at: OFF, dead: false, hits: vec![], out: vec![], calls: vec![] };
        y.watch(foe, |_| {});
        y.run(3_000);
        y
    }

    fn count(&self) -> usize {
        posts(DOOR, self.h.all[0].site.as_ref(), 1).len()
    }

    fn watch(&mut self, foe: bool, change: impl Fn(&mut Watch)) {
        let men = vec![Man { mine: true, ..Man::default() }; self.count()];
        let mut w = Watch { home: BASE, tier: 1, foe, alarm: false, men };
        change(&mut w);
        self.h.guards.set(vec![w]);
    }

    fn run(&mut self, ms: u64) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 50;
            let me = (self.g.player.unwrap(), self.at, self.dead);
            let mut around = Around { street: &mut self.street, passers: &mut self.passers, hits: std::mem::take(&mut self.hits) };
            self.h.guard(&mut self.g, self.now, Some(me), &mut around, &mut self.out);
            for (_, got) in self.h.calls.step(self.now) {
                drop(got);
            }
            self.calls.extend(self.h.calls.take());
        }
    }

    fn made(&self) -> Vec<Entity> {
        self.g.created.iter().copied().filter(|e| self.g.existing.contains(e)).collect()
    }

    fn asked(&self, route: &str) -> usize {
        let mut numbers: Vec<u32> = self.calls.iter().filter(|c| c.route == route).map(|c| c.number).collect();
        numbers.dedup();
        numbers.len()
    }
}

#[test]
fn those_of_ones_own_group_stand_at_their_post_armed_and_hurt_nobody() {
    let mut y = Yard::new(false);
    let made = y.made();
    assert_eq!(made.len(), y.count());
    let at = posts(DOOR, y.h.all[0].site.as_ref(), 1);
    for (e, p) in made.iter().zip(&at) {
        let c = y.g.coords[e];
        assert!((c[0] - p.at[0]).abs() < 0.01 && (c[1] - p.at[1]).abs() < 0.01 && (c[2] - 11.0).abs() < 0.01);
        assert!(kit(1).models.contains(&y.g.models[e]) && y.g.copies_hold[e] == kit(1).weapon);
        assert!(!y.g.fair.contains(e), "a friend's");
    }
    y.at = ON;
    y.g.in_hand = Some(kit(1).weapon);
    y.run(30_000);
    assert!(y.g.attacks.is_empty() && y.asked(talk::ALARM) == 0);
    assert!(y.street.posts.len() == made.len());
    // Another game's from now on.
    y.watch(false, |w| w.men.iter_mut().for_each(|m| m.mine = false));
    y.run(100);
    assert!(y.made().is_empty() && y.street.posts.is_empty());
}

#[test]
fn a_stranger_is_told_to_go_then_fought_and_left_alone_once_away() {
    let mut y = Yard::new(true);
    y.run(20_000);
    assert!(y.g.attacks.is_empty(), "the street is everybody's");
    y.at = ON;
    y.run(5_000);
    assert!(y.g.attacks.is_empty());
    // Gone in time.
    y.at = OFF;
    y.run(20_000);
    assert!(y.g.attacks.is_empty() && y.asked(talk::ALARM) == 0);
    y.at = ON;
    y.run(16_000);
    let me = y.g.player.unwrap();
    assert!(y.made().iter().all(|e| y.g.attacks.contains(&(*e, me))), "{:?}", y.g.attacks);
    assert!(y.asked(talk::ALARM) >= 1);
    // Out of there, and a minute on: back to their post.
    let first = y.made()[0];
    y.g.coords.insert(first, [35.0, 20.0, 11.0]);
    y.at = OFF;
    y.run(61_000);
    let n = y.g.attacks.len();
    y.run(40_000);
    assert_eq!(y.g.attacks.len(), n, "it is over");
    let c = y.g.coords[&first];
    assert!((c[0] - DOOR[0]).hypot(c[1] - DOOR[1]) < 3.0, "{c:?}");
}

#[test]
fn a_gun_out_on_the_grounds_or_an_alarm_is_a_reason_at_once() {
    let mut y = Yard::new(true);
    y.at = ON;
    y.g.in_hand = Some(kit(1).weapon);
    y.run(3_000);
    assert!(y.g.attacks.is_empty());
    y.g.aiming = true;
    y.run(1_500);
    assert!(!y.g.attacks.is_empty());
    let mut y = Yard::new(true);
    y.watch(true, |w| w.alarm = true);
    y.run(500);
    assert!(!y.g.attacks.is_empty(), "someone else's doing");
    let n = y.g.attacks.len();
    y.dead = true;
    y.run(10_000);
    assert_eq!(y.g.attacks.len(), n, "not after a dead one");
}

#[test]
fn who_falls_is_told_lies_there_and_another_comes_when_the_server_says() {
    let mut y = Yard::new(true);
    let first = y.made()[0];
    let me = y.g.player.unwrap();
    y.g.harms.insert((first, me));
    y.g.health.get_mut(&first).unwrap().0 = 100;
    y.run(500);
    assert!(!y.g.attacks.is_empty() && y.asked(talk::ALARM) == 1, "hurt from the street too");
    y.g.health.get_mut(&first).unwrap().0 = 0;
    y.run(500);
    assert_eq!(y.asked(talk::GUARD_DOWN), 1);
    let down = y.calls.iter().find(|c| c.route == talk::GUARD_DOWN).unwrap();
    assert_eq!(serde_json::from_str::<Named>(&down.body).unwrap().slot, 0);
    let dead = |w: &mut Watch| w.men[0] = Man { dead: true, ..Man::default() };
    y.watch(true, dead);
    y.run(10_000);
    assert!(y.made().contains(&first));
    y.run(60_000);
    assert!(!y.made().contains(&first) && y.made().len() == y.count() - 1);
    y.watch(true, |_| {});
    y.run(3_000);
    assert_eq!(y.made().len(), y.count());
}

#[test]
fn what_another_does_to_one_of_ours_is_done_here() {
    let mut y = Yard::new(true);
    let first = y.made()[0];
    let hit = |victim| Hit { victim, weapon: UNARMED, damage: 60, kind: Kind::Shot, down: false };
    y.hits.push(hit(77));
    y.run(100);
    assert!(y.made().iter().all(|e| y.g.health.get(e).is_none_or(|h| h.0 == 200)), "nobody by that name");
    y.h.guards.named(0, 77);
    y.hits.push(hit(77));
    y.run(100);
    assert_eq!(y.g.health[&first].0, 140);
}

#[test]
fn leaving_the_streets_takes_them_along() {
    let mut y = Yard::new(true);
    let mut around = Around { street: &mut y.street, passers: &mut y.passers, hits: vec![] };
    y.h.guard(&mut y.g, y.now, None, &mut around, &mut y.out);
    assert!(y.made().is_empty() && y.street.posts.is_empty());
    // Out again.
    y.run(3_000);
    assert_eq!(y.made().len(), y.count());
}
