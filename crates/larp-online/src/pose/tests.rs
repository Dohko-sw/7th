use std::sync::atomic::Ordering;

use seventh_proto::{Pose, Timeline};

use super::title::fake::Body;
use super::*;
use crate::net::{ConnState, RemoteView};
use crate::remotes::fake::FakeGame;

const BONES: usize = 30;
const MOVED: usize = 20;
/// The shared clock is this far from ours.
const OFFSET: i64 = 1_000_000;

/// A game with its own threads' side: the bodies of the player and of the copy of player 3.
struct Side {
    g: FakeGame,
    peds: RemotePeds,
    poses: Poses,
    net: Shared,
    own: Box<Body>,
    copy: Box<Body>,
}

fn side(bones: usize) -> Side {
    let mut g = FakeGame::in_world();
    g.loaded_models.insert(7);
    let mut net = Shared::new("me");
    net.state = ConnState::Welcomed { id: 1 };
    (net.offset, net.relays_bones, net.session) = (Some(OFFSET), true, 1);
    let view = RemoteView {
        net: 3,
        owner: 3,
        kind: 1,
        name: "Bob".into(),
        look: None,
        level: None,
        manner: Default::default(),
        model: None,
        seat: None,
        way: None,
        condition: None, paint: None, tow: None,
        dead: false,
        timeline: Timeline::default(),
        last_rx: 0,
    };
    net.remotes.insert(3, view);
    let (own, copy) = (Body::new(BONES), Body::new(bones));
    g.skeletons.insert(g.player.unwrap(), own.at());
    let board = Box::leak(Box::new(Board::new()));
    Side { g, peds: RemotePeds::new(7), poses: Poses::on(board, || true), net, own, copy }
}

fn info() -> RemoteInfo {
    RemoteInfo {
        net: 3,
        look: None,
        manner: Default::default(),
        pose: Some(Pose::default()),
        seat: None,
        way: None,
        dead: false,
        npc: None,
        fresh: true,
    }
}

impl Side {
    /// One frame, as the tick and then the game's threads do it; what is sent.
    fn frame(&mut self, now: u64, nearest: f32) -> (Option<Bones>, RemoteInfo) {
        let me = self.g.player.unwrap();
        let sent = self.poses.own(&mut self.g, now, &self.net, me, false, Some(nearest));
        (sent, self.as_info(now, info()))
    }

    /// The part of the others: player 3 as this says.
    fn as_info(&mut self, now: u64, i: RemoteInfo) -> RemoteInfo {
        let mut infos = [i];
        self.poses.clock(now, &self.net, &mut infos);
        self.peds.posed = [3].into_iter().filter(|&n| self.poses.moves(n)).collect();
        self.peds.update(&mut self.g, now, &infos);
        if let Some(e) = self.peds.get(3).and_then(|p| p.ped) {
            self.g.skeletons.insert(e, self.copy.at());
        }
        self.poses.show(&mut self.g, now, &self.net, &self.peds);
        self.own.frame(self.poses.board, MOVED);
        self.copy.frame(self.poses.board, MOVED);
        infos[0]
    }

    fn arrives(&mut self, now: u64, b: Bones) {
        self.net.bones.lock().unwrap().push_back((3, (now as i64 + OFFSET) as u32, b));
    }
}

fn yaw(a: f32) -> [f32; 4] {
    [0.0, 0.0, (a / 2.0).sin(), (a / 2.0).cos()]
}

#[test]
fn what_one_player_does_is_on_their_copy_a_moment_later_and_gone_when_poses_stop() {
    let (mut a, mut b) = (side(BONES), side(BONES));
    let mut on_way: Vec<(u64, Bones)> = Vec::new();
    let mut worst = 0.0f32;
    for now in (10_000..20_000u64).step_by(16) {
        // Bone 7 of the first player turns; what hangs on it goes with it.
        let turn = |t: f32| (t / 700.0).sin();
        for i in 7..BONES {
            a.own.draw(i, yaw(turn(now as f32)), [0.0, 0.0, 0.1 * i as f32]);
        }
        let x = (now - 10_000) as f32 / 1_000.0 * 1.4;
        let t = (now as i64 + OFFSET) as u32;
        let at = Pose { pos: [x, 0.0, 10.0], vel: [1.4, 0.0, 0.0], ..Pose::default() };
        b.net.remotes.get_mut(&3).unwrap().timeline.push(t, at);
        if let Some(sent) = a.frame(now, 5.0).0 {
            on_way.push((now + 30, Bones { t, ..sent }));
        }
        let (here, rest) = on_way.into_iter().partition(|p| p.0 <= now);
        on_way = rest;
        here.into_iter().for_each(|(_, p)| b.arrives(now, p));
        let shown = b.frame(now, 5.0).1;
        if now > 13_000 {
            let behind = b.poses.shown[&3].play.behind() as f32;
            assert!((40.0..=70.0).contains(&behind), "{behind}");
            let is = b.copy.turn(7);
            worst = worst.max((2.0 * is[2].atan2(is[3]) - turn(now as f32 - behind)).abs());
            // The body is where it was at that very moment.
            assert!((shown.pose.unwrap().pos[0] - (x - 1.4 * behind / 1_000.0)).abs() < 0.01);
            let ped = b.peds.get(3).unwrap().ped.unwrap();
            assert!((b.g.coords[&ped][0] - shown.pose.unwrap().pos[0]).abs() < 0.006, "put there");
            assert_eq!(b.copy.turn(25), yaw(0.0), "worked out here");
        }
    }
    assert!(worst < 0.03, "{worst}");
    assert!(b.poses.moves(3));
    for now in (20_000..20_700u64).step_by(16) {
        b.frame(now, 5.0);
    }
    assert!(!b.poses.moves(3) && b.copy.turn(7) == yaw(0.0));
    let behind = b.poses.shown[&3].play.behind();
    assert!(behind > 35, "eased back, not jumped: {behind}");
}

#[test]
fn a_copy_that_climbs_in_does_it_by_itself_and_takes_the_bones_again_in_the_seat() {
    let mut b = side(BONES);
    let car = [77, 0];
    b.g.add_vehicle(car, 5, [1.0, 0.0, 0.0]);
    let run = |b: &mut Side, from: u64, i: RemoteInfo| {
        for now in (from..from + 1_500).step_by(16) {
            let t = (now as i64 + OFFSET) as u32;
            if now % 48 < 16 {
                let own = b.own.rig();
                b.arrives(now, Bones { rig: own, ..super::play::tests::pose((now / 48) as u16, t, 1.0) });
            }
            b.as_info(now, i);
        }
        b.copy.turn(7) != yaw(0.0)
    };
    assert!(run(&mut b, 10_000, info()));
    let way = Some(crate::remotes::Way { into: Some((car, 0)), out: false, at: 1 });
    assert!(!run(&mut b, 11_500, RemoteInfo { way, ..info() }), "the game's own climb");
    let seat = Some(crate::remotes::Seat { car: Some(car), seat: 0 });
    b.g.seated.insert(b.peds.get(3).unwrap().ped.unwrap(), (car, 0));
    assert!(run(&mut b, 13_000, RemoteInfo { way, seat, ..info() }));
}

#[test]
fn another_rig_is_walked_as_before() {
    let (mut a, mut b) = (side(BONES), side(BONES + 1));
    for now in (10_000..14_000u64).step_by(16) {
        let t = (now as i64 + OFFSET) as u32;
        b.net.remotes.get_mut(&3).unwrap().timeline.push(t, Pose::default());
        for i in 7..BONES {
            a.own.draw(i, yaw((now % 1_000) as f32 / 1_000.0), [0.0, 0.0, 0.1 * i as f32]);
        }
        if let Some(sent) = a.frame(now, 5.0).0 {
            b.arrives(now, Bones { t, ..sent });
        }
        b.frame(now, 5.0);
        assert!(!b.poses.moves(3) && b.copy.turn(7) == yaw(0.0));
    }
    assert!(b.poses.shown[&3].differs);
    assert_eq!(b.poses.board.written.load(Ordering::Relaxed), 0);
}

#[test]
fn alone_or_with_a_server_that_knows_none_nothing_is_sent() {
    let mut a = side(BONES);
    let sent = |a: &mut Side, from: u64, far: f32| (from..from + 3_000).step_by(16).filter(|&t| a.frame(t, far).0.is_some()).count();
    assert!(sent(&mut a, 10_000, 5.0) > 10);
    assert_eq!(sent(&mut a, 20_000, 100.0), 0);
    a.net.relays_bones = false;
    assert_eq!(sent(&mut a, 30_000, 5.0), 0);
}

#[test]
fn without_the_hooks_everything_is_as_before() {
    let mut b = side(BONES);
    b.poses.live = || false;
    for now in (10_000..12_000u64).step_by(16) {
        let t = (now as i64 + OFFSET) as u32;
        b.arrives(now, super::play::tests::pose((now / 16) as u16, t, 1.0));
        let (sent, shown) = b.frame(now, 5.0);
        assert!(sent.is_none() && shown == info() && !b.poses.moves(3));
    }
    assert!(b.net.bones.lock().unwrap().is_empty(), "they do not pile up");
}
