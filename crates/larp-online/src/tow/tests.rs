use super::*;
use crate::cars::CarInfo;
use crate::remotes::fake::FakeGame;
use seventh_house::haul::truck;
use seventh_proto::{Model, Pose};

const ME: Entity = [0x5EED, 1];
const TRUCK: Entity = [77, 0];
const TRAILER: Entity = [78, 0];
const AT: [f32; 3] = [0.0, 0.0, 10.0];
const HAS: [u16; 2] = [40, 41];

struct World {
    g: FakeGame,
    cars: Cars,
    tow: Tow,
    view: View,
    now: u64,
}

fn world() -> World {
    let mut g = FakeGame::in_world();
    g.add_vehicle(TRUCK, truck(0), AT);
    // Nobody turned: ahead is north.
    g.add_vehicle(TRAILER, trailer(0), [0.0, -9.0, 10.0]);
    for e in [TRUCK, TRAILER] {
        g.loaded_models.insert(g.models[&e]);
        g.rotations.insert(e, [0.0; 3]);
    }
    World { g, cars: Cars::default(), tow: Tow::default(), view: View { session: 1, ..View::default() }, now: 1_000 }
}

impl World {
    /// Frames for so long; what went out.
    fn run(&mut self, ms: u64) -> Vec<Outgoing> {
        let (mut out, end) = (Vec::new(), self.now + ms);
        while self.now < end {
            self.now += 16;
            self.tow.step(&mut self.g, self.now, ME, &mut self.cars, &self.view, &mut out);
            self.cars.update(&mut self.g, self.now, ME, AT, &self.view, &mut out);
        }
        out
    }

    /// Both are mine, and the server said so.
    fn mine(&mut self) {
        // The session is seen first: what was there before it is not shared.
        self.run(16);
        let mut out = Vec::new();
        self.cars.own(&mut self.g, self.now, TRUCK, &mut out);
        self.cars.own(&mut self.g, self.now, TRAILER, &mut out);
        assert_eq!(out.len(), 2);
        for (i, net) in HAS.into_iter().enumerate() {
            self.view.mine.insert(i as u16 + 1, net);
            self.view.owned.insert(net);
        }
        self.run(50);
    }

    fn sit(&mut self) {
        self.g.seated.insert(ME, (TRUCK, -1));
    }

    /// Another player drives both, and his game says what hangs behind.
    fn theirs(&mut self) {
        let info = |net: u16, e: Entity, at: [f32; 3]| {
            let pose = Some(Pose { pos: at, ..Pose::default() });
            CarInfo { net, model: Some(Model { model: self.g.models[&e], look: 0 }), pose, ahead: pose, condition: None, paint: None }
        };
        self.view.cars = vec![info(HAS[0], TRUCK, AT), info(HAS[1], TRAILER, [0.0, -9.0, 10.0])];
        self.view.riders = vec![(3, HAS[0], -1)];
        self.view.driven = [HAS[0]].into();
        self.view.tows = [(HAS[0], HAS[1])].into();
    }
}

fn says(out: &[Outgoing]) -> Vec<(u16, u16)> {
    let of = |o: &Outgoing| match o {
        Outgoing::NodeOf { net, node: NODE_TOW, data } => Some((*net, u16::from_le_bytes([data[0], data[1]]))),
        _ => None,
    };
    out.iter().filter_map(of).collect()
}

fn moves(out: &[Outgoing], of: u16) -> usize {
    out.iter().filter(|o| matches!(o, Outgoing::MoveOf { net, .. } if *net == of)).count()
}

#[test]
fn a_truck_says_what_it_pulls_and_both_poses_go_together() {
    let mut w = world();
    w.mine();
    w.sit();
    w.g.hitch(TRUCK, TRAILER, HOOK_M);
    let out = w.run(1_000);
    assert_eq!(says(&out), [(40, 41)], "once");
    let out = w.run(1_000);
    assert!(says(&out).is_empty());
    assert!(moves(&out, 40) >= 20 && moves(&out, 40) == moves(&out, 41));
    // In one go: no frame has the one without the other.
    let order: Vec<u16> = out.iter().filter_map(|o| if let Outgoing::MoveOf { net, .. } = o { Some(*net) } else { None }).collect();
    assert!(order.chunks(2).all(|p| p == [40, 41]));
}

#[test]
fn one_that_came_loose_is_said_and_backing_up_hooks_it_on_again() {
    let mut w = world();
    w.mine();
    w.sit();
    w.g.hitch(TRUCK, TRAILER, HOOK_M);
    w.run(500);
    w.g.unhitch(TRUCK);
    assert!(says(&w.run(300)).is_empty(), "a hiccup is nothing");
    assert_eq!(says(&w.run(1_000)), [(40, 0)]);
    w.run(LOOSE_MS);
    assert!(w.g.hitched.is_empty(), "only backing up");
    w.g.velocities.insert(TRUCK, [0.0, -1.0, 0.0]);
    assert_eq!(says(&w.run(500)), [(40, 41)]);
    // One that is ahead is not behind.
    w.g.unhitch(TRUCK);
    w.g.coords.insert(TRAILER, [0.0, 9.0, 10.0]);
    w.run(2 * LOOSE_MS);
    assert!(w.g.hitched.is_empty());
}

#[test]
fn the_others_trucks_and_trailers_are_placed_and_pull_at_nothing() {
    let mut w = world();
    w.mine();
    w.g.hitch(TRUCK, TRAILER, HOOK_M);
    // Someone else took both.
    w.view.owned.clear();
    w.theirs();
    w.run(600);
    assert!(w.g.hitched.is_empty() && w.g.through.contains(&(TRUCK, TRAILER)));
    w.view.tows.clear();
    w.run(600);
    assert!(w.g.through.is_empty());
}

#[test]
fn who_takes_the_wheel_gets_the_trailer_too() {
    let mut w = world();
    w.mine();
    w.view.owned.clear();
    w.theirs();
    w.run(600);
    // The truck is mine again, its driver gone; the trailer is still theirs.
    w.sit();
    w.view.riders.clear();
    w.view.driven.clear();
    w.view.cars.remove(0);
    w.view.tows.clear();
    w.view.owned.insert(HAS[0]);
    let out = w.run(600);
    assert!(out.contains(&Outgoing::Take { net: HAS[1] }), "{out:?}");
    assert!(w.g.hitched.is_empty(), "not before it is mine");
    w.view.cars.clear();
    w.view.owned.insert(HAS[1]);
    let out = w.run(1_500);
    assert_eq!(w.g.hitched.get(&TRUCK), Some(&TRAILER));
    assert!(says(&out).is_empty(), "as was said already");
    assert!(moves(&out, 41) > 20 && !w.cars.shares(TRAILER), "not one of the street's");
}

#[test]
fn a_trailer_someone_pulls_is_let_go_of() {
    let mut w = world();
    w.mine();
    w.sit();
    w.view.owned.remove(&HAS[1]);
    w.theirs();
    w.view.cars.remove(0);
    (w.view.riders, w.view.driven, w.view.tows) = (vec![(3, 50, -1)], [50].into(), [(50, HAS[1])].into());
    w.g.hitch(TRUCK, TRAILER, HOOK_M);
    let out = w.run(600);
    assert!(w.g.hitched.is_empty() && !out.iter().any(|o| matches!(o, Outgoing::Take { .. })));
}
