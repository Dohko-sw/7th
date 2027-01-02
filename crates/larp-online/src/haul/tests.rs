use super::*;
use crate::cars::View;
use crate::net::ConnState;
use crate::remotes::fake::FakeGame;
use seventh_house::haul::{trailer, truck};

const DOOR: [f32; 4] = [0.0, 0.0, 10.0, 0.0];
const ME: Entity = [0x5EED, 1];

struct World {
    g: FakeGame,
    h: Haul,
    cars: Cars,
    tow: Tow,
    view: View,
    net: Shared,
    now: u64,
    out: Vec<Outgoing>,
}

fn world() -> World {
    let mut g = FakeGame::in_world();
    g.coords.insert(ME, [0.0, 0.0, 10.0]);
    g.rotations.insert(ME, [0.0; 3]);
    g.ground = Some(9.0);
    g.loaded_models.extend([truck(0), trailer(0)]);
    let mut net = Shared::new("me");
    net.state = ConnState::Welcomed { id: 7 };
    *hand() = Hand::new();
    World { g, h: Haul::default(), cars: Cars::default(), tow: Tow::default(), view: View { session: 1, ..View::default() }, net, now: 1_000, out: vec![] }
}

fn car(id: u32, at: [f32; 3]) -> Near {
    Near { handle: [u64::from(id), 9], id, kind: crowd::Kind::Vehicle, model: 5, pos: at, heading: 0.0, mission: false, player: false, dead: false, train: false, ride: None }
}

impl World {
    fn says(&mut self, number: u32, body: &impl serde::Serialize) {
        let says = Says { number, ok: true, body: serde_json::to_string(body).unwrap() };
        assert!(hear(&mut self.net.haul, &says, self.now));
    }

    fn build(&mut self, lot: i64, road: bool, at: [f32; 4]) {
        self.says(BUILD, &Build { lot, truck: Some(truck(0)), trailer: Some(trailer(0)), at, road });
    }

    /// Frames for so long, with what the traffic does in them; the server answers what is claimed.
    fn run(&mut self, ms: u64, street: impl Fn(u64) -> Vec<Near>) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 20;
            self.g.street = street(self.now);
            self.h.step(&mut self.g, self.now, ME, false, false, &self.net, &mut self.cars, &mut self.tow, &mut self.out);
            self.cars.update(&mut self.g, self.now, ME, [0.0, 0.0, 10.0], &self.view, &mut self.out);
            for o in &self.out {
                if let Outgoing::Claim { local, .. } = o {
                    self.view.mine.insert(*local, 100 + local);
                    self.view.owned.insert(100 + local);
                }
            }
        }
    }

    fn asked(&self, route: &str) -> Vec<String> {
        let of = |o: &Outgoing| if let Outgoing::Call(c) = o { (c.route == route).then(|| c.body.clone()) } else { None };
        self.out.iter().filter_map(of).collect()
    }
}

/// East along a road 40 m north of the door, 12 m/s; gone after half a minute.
fn drives(now: u64) -> Vec<Near> {
    vec![car(3, [-60.0 + (now % 30_000) as f32 * 0.012, 40.0, 9.5])]
}

#[test]
fn a_way_driven_straight_is_a_place_for_a_truck() {
    let along: Vec<[f32; 3]> = (0..6).map(|i| [0.0, i as f32 * 6.0, 9.0]).collect();
    let s = lane(&along).unwrap();
    assert_eq!(([s[0], s[1], s[2]], s[3].abs() < 1e-4), ([0.0, 30.0, 9.0], true), "north is 0");
    assert_eq!(lane(&along[..3]), None, "not far enough");
    let bends: Vec<[f32; 3]> = (0..6).map(|i| [(i * i) as f32 * 0.8, i as f32 * 6.0, 9.0]).collect();
    assert_eq!(lane(&bends), None);
    let climbs: Vec<[f32; 3]> = (0..6).map(|i| [0.0, i as f32 * 6.0, i as f32]).collect();
    assert_eq!(lane(&climbs), None);
    let east: Vec<[f32; 3]> = (0..6).map(|i| [i as f32 * 6.0, 0.0, 9.0]).collect();
    let back = ahead(lane(&east).unwrap(), -APART_M);
    assert!((back[0] - 20.5).abs() < 0.01 && back[1].abs() < 0.01, "{back:?}");
    assert!(!is_free(&[car(1, [0.0, 22.0, 9.0])], s, None) && is_free(&[car(1, [0.0, 22.0, 9.0])], s, Some(1)) && is_free(&[car(1, [6.0, 22.0, 9.0])], s, None));
}

#[test]
fn a_truck_comes_where_the_traffic_drives_with_its_trailer_and_the_server_is_told() {
    let mut w = world();
    w.build(7, true, DOOR);
    w.run(6_000, drives);
    assert_eq!(w.g.created.len() + w.g.hitched.len(), w.g.created.len() + 1, "{:?}", w.h.rig);
    let (&truck, &trailer) = w.g.hitched.iter().next().unwrap();
    let (a, b) = (w.g.coords[&truck], w.g.coords[&trailer]);
    assert!((a[1] - 40.0).abs() < 0.1 && (a[0] - b[0] - APART_M).abs() < 0.1, "{a:?} {b:?}");
    let made: Made = serde_json::from_str(&w.asked(haul::MADE)[0]).unwrap();
    assert_eq!((made.lot, made.truck, made.trailer), (7, w.cars.net_of(truck), w.cars.net_of(trailer)));
    assert!(made.truck.is_some() && made.trailer.is_some() && w.h.rig.is_none());
    assert!(w.out.iter().any(|o| matches!(o, Outgoing::NodeOf { node: seventh_proto::NODE_TOW, .. })), "the others know what it pulls");
    // Asked once more, it is another one; the same answer is not made twice.
    w.run(1_000, drives);
    assert_eq!(w.asked(haul::MADE).len(), 1);
}

#[test]
fn with_no_traffic_it_comes_in_front_of_the_player_where_there_is_room() {
    let mut w = world();
    w.build(7, true, DOOR);
    w.run(ASK_MS - 2_000, |_| vec![]);
    assert!(matches!(w.h.rig, Some((_, Rig::Seeks { asked: false, .. }))));
    w.run(5_000, |_| vec![car(8, [0.0, 25.0, 9.5])]);
    assert!(matches!(w.h.rig, Some((_, Rig::Seeks { asked: true, .. }))), "a car stands there");
    w.run(6_000, |_| vec![]);
    let (&truck, &trailer) = w.g.hitched.iter().next().unwrap();
    assert!(w.g.coords[&truck][1] > w.g.coords[&trailer][1] && w.g.coords[&trailer][1] - TAIL_M > PLAYER_M - 0.1, "not on them");
    assert_eq!(w.asked(haul::MADE).len(), 1);
}

#[test]
fn one_the_game_refuses_is_asked_for_again_by_the_server() {
    let mut w = world();
    w.g.refused_models.insert(trailer(0));
    w.build(7, false, [0.0, 30.0, 9.0, 0.0]);
    w.run(MAKES_MS + 1_000, |_| vec![]);
    assert!(w.h.rig.is_none() && w.asked(haul::MADE).is_empty());
    w.g.refused_models.clear();
    w.build(7, false, [0.0, 30.0, 9.0, 0.0]);
    w.run(5_000, |_| vec![]);
    // Right where it was told: the trailer there, its truck ahead.
    let (&truck, &trailer) = w.g.hitched.iter().next().unwrap();
    assert_eq!((w.g.coords[&trailer][1], w.g.coords[&truck][1]), (30.0, 30.0 + APART_M));
    assert_eq!(w.asked(haul::MADE).len(), 1);
}

#[test]
fn the_truck_one_still_drives_is_not_made_twice() {
    let mut w = world();
    let (t, b) = ([50, 0], [51, 0]);
    w.g.add_vehicle(t, truck(0), [0.0, 0.0, 10.0]);
    w.g.add_vehicle(b, trailer(0), [0.0, -9.0, 10.0]);
    w.g.seated.insert(ME, (t, -1));
    w.g.hitched.insert(t, b);
    let mut out = vec![];
    w.cars.own(&mut w.g, 0, t, &mut out);
    w.cars.own(&mut w.g, 0, b, &mut out);
    w.out = out;
    w.build(9, false, [0.0, -9.0, 10.0, 0.0]);
    let had = w.g.next_handle;
    w.run(1_000, |_| vec![]);
    assert_eq!((w.g.next_handle, w.asked(haul::MADE).len()), (had, 1));
}

#[test]
fn the_way_and_the_circle_lead_to_the_point_and_the_players_own_way_comes_back() {
    let mut w = world();
    w.g.waypoint = Some([5.0, 6.0]);
    let n = Now { step: Step::Drive, at: Some([2_900.0, 200.0, 4.0]), grams: 50_000, ..Now::default() };
    w.says(NOW, &Some(&n));
    w.run(100, |_| vec![]);
    assert_eq!((w.g.waypoint, rings::of(By::Haul)), (Some([2_900.0, 200.0]), vec![([2_900.0, 200.0, 4.0], DROP_M)]));
    // Someone else drives: after them, and no more often than it is worth.
    w.says(NOW, &Some(&Now { step: Step::Follow, at: Some([100.0, 0.0, 4.0]), ..n.clone() }));
    w.run(100, |_| vec![]);
    assert_eq!((w.g.waypoint, rings::of(By::Haul)), (Some([2_900.0, 200.0]), vec![]));
    w.run(WAY_MS, |_| vec![]);
    assert_eq!(w.g.waypoint, Some([100.0, 0.0]));
    w.says(NOW, &None::<Now>);
    w.run(100, |_| vec![]);
    assert_eq!(w.g.waypoint, Some([5.0, 6.0]));
    // One they put there themselves meanwhile is theirs.
    w.says(NOW, &Some(&n));
    w.run(100, |_| vec![]);
    w.g.waypoint = Some([77.0, 77.0]);
    w.says(NOW, &None::<Now>);
    w.run(100, |_| vec![]);
    assert_eq!(w.g.waypoint, Some([77.0, 77.0]));
}

#[test]
fn a_heap_is_bags_on_the_ground_and_the_key_held_there_takes_from_it() {
    let mut w = world();
    let bag = seventh_house::catalogue::key("prop_am_con_bag_player_duffle_01a");
    w.g.loaded_models.insert(bag);
    let heap = |id, at, kg: i64| Sign { id, at, heap: Some(kg * KG), own: false };
    w.says(SIGNS, &vec![heap(4, [1.0, 1.0, 11.0], 250), heap(5, [900.0, 0.0, 10.0], 250), Sign { id: 6, at: [300.0, 0.0, 0.0], heap: None, own: false }]);
    w.run(1_500, |_| vec![]);
    assert_eq!((w.h.cash.there(&w.g), w.h.heaps.len()), (3, 1), "one for each hundred kilos, and only close by");
    assert!(hand().offer);
    for t in 0..80 {
        hand().act(true, b'E', true, w.now + t * 20);
    }
    w.run(100, |_| vec![]);
    assert!(w.asked(haul::PICK).is_empty(), "a key held before does not count");
    hand().act(false, b'E', true, w.now);
    for t in 0..80 {
        hand().act(true, b'E', true, w.now + t * 20);
    }
    w.run(100, |_| vec![]);
    assert_eq!(w.asked(haul::PICK), ["{\"lot\":4}"]);
    w.says(SIGNS, &Vec::<Sign>::new());
    w.run(600, |_| vec![]);
    assert!(!hand().offer && w.h.cash.there(&w.g) == 0);
}

#[test]
fn what_is_refused_is_said_and_the_panel_knows_what_may_be_sent() {
    let mut t = Told::default();
    let says = |number, ok, body: String| Says { number, ok, body };
    assert!(hear(&mut t, &says(ASKS + 3, false, format!("{}Il te faut un sac.", seventh_house::heist::NO)), 0));
    assert!(!hear(&mut t, &says(ASKS + COUNT, true, "{}".into()), 0) && !hear(&mut t, &says(haul::NOW - 1, true, "{}".into()), 0));
    let kind = haul::Kind { what: seventh_house::loot::Loot::Bills, name: "Billets".into(), n: 50, grams: KG, price: 1 };
    let store = haul::Store { home: 1, name: "Le Phare".into(), base: false, kinds: vec![kind], ride: None, trailer: 1, rent: 1, most: 12, cash: 0, card: 0, group: None };
    let mut s = Sight { store: Some(store), ..Sight::default() };
    hear(&mut t, &says(ASKS, true, serde_json::to_string(&s).unwrap()), 0);
    assert_eq!(t.line.as_deref(), Some("50 kg à Le Phare"));
    s.store.as_mut().unwrap().kinds.clear();
    hear(&mut t, &says(ASKS, true, serde_json::to_string(&s).unwrap()), 0);
    assert_eq!(t.line, None);
}
