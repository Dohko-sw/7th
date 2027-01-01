use super::*;
use crate::net::{ConnState, RemoteView};
use crate::remotes::RemoteInfo;
use crate::remotes::fake::FakeGame;
use seventh_proto::fight::{EVENT_HIT, Hit, SAFE_MS};
use seventh_proto::Pose;

const PISTOL: u32 = 0x362C_337E;
const KNIFE: u32 = 0x6B99_2EEE;
const BETO: u16 = 3;

/// The player, and the copy of Beto two metres north of them.
struct Ring {
    g: FakeGame,
    f: Fight,
    peds: RemotePeds,
    passers: RemotePeds,
    net: Shared,
    me: Entity,
    now: u64,
    dead: bool,
    out: Vec<Outgoing>,
}

fn info(net: u16, dead: bool) -> RemoteInfo {
    RemoteInfo {
        net,
        look: None,
        manner: Default::default(),
        pose: Some(Pose { pos: [0.0, 2.0, 10.0], ..Pose::default() }),
        seat: None,
        way: None,
        dead,
        npc: None,
        fresh: true,
    }
}

fn view(net: u16, name: &str) -> RemoteView {
    RemoteView {
        net,
        owner: net,
        kind: ENTITY_PLAYER,
        name: name.into(),
        look: None,
        level: None,
        manner: Default::default(),
        model: None,
        seat: None,
        way: None,
        condition: None, paint: None, tow: None,
        dead: false,
        timeline: Default::default(),
        last_rx: 0,
    }
}

impl Ring {
    fn new() -> Ring {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(7);
        g.new_health = 200;
        let me = g.player.unwrap();
        g.health.insert(me, (150, 200));
        let mut net = Shared::new("Ana");
        net.state = ConnState::Welcomed { id: 7 };
        net.session = 1;
        net.remotes.insert(BETO, view(BETO, "Beto"));
        let mut r = Ring { g, f: Fight::default(), peds: RemotePeds::new(7), passers: RemotePeds::default(), net, me, now: 1_000, dead: false, out: vec![] };
        r.frames(20);
        assert!(r.g.fair.contains(&r.copy()), "someone to fight");
        r
    }

    fn copy(&self) -> Entity {
        self.peds.get(BETO).and_then(|p| p.ped).expect("Beto's copy")
    }

    fn frame(&mut self) {
        self.now += 16;
        let of = |kind| self.net.remotes.values().filter(move |r| r.kind == kind).map(|r| info(r.net, r.dead)).collect::<Vec<_>>();
        let (players, others) = (of(ENTITY_PLAYER), of(ENTITY_PED));
        self.peds.update(&mut self.g, self.now, &players);
        self.passers.update(&mut self.g, self.now, &others);
        self.f.look(&mut self.g, self.now, self.me, self.dead);
        self.f.step(&mut self.g, self.now, &self.net, self.me, self.dead, &mut self.peds, &mut self.passers, &mut self.out);
    }

    fn frames(&mut self, n: usize) {
        (0..n).for_each(|_| self.frame());
    }

    /// The game takes so much from Beto's copy.
    fn loses(&mut self, by: i32) {
        let c = self.copy();
        self.g.health.get_mut(&c).unwrap().0 -= by;
    }

    fn hits(&mut self) -> Vec<Hit> {
        let event = |o| match o {
            Outgoing::Event { event: EVENT_HIT, data } => Hit::decode(&data),
            _ => None,
        };
        std::mem::take(&mut self.out).into_iter().filter_map(event).collect()
    }

    fn told(&mut self, what: Act) {
        self.net.fights.lock().unwrap().push_back(Told { from: BETO, at: self.now, what });
    }

    fn struck(&mut self, damage: u16, down: bool) {
        self.told(Act::Hit(Hit { victim: 7, weapon: UNARMED, damage, kind: Kind::Blow, down }));
        self.frame();
    }

    fn mine(&self) -> i32 {
        self.g.health[&self.me].0
    }

    fn fire(&mut self) {
        (self.g.in_hand, self.g.shooting) = (Some(PISTOL), true);
        self.frame();
        self.g.shooting = false;
    }
}

#[test]
fn a_blow_is_told_once_and_the_copy_is_whole_again() {
    let mut r = Ring::new();
    r.g.swings = true;
    r.frame();
    r.loses(22);
    r.frame();
    let blow = Hit { victim: BETO, weapon: UNARMED, damage: 22, kind: Kind::Blow, down: false };
    assert_eq!(r.hits(), [blow]);
    assert_eq!(r.g.health[&r.copy()].0, 200);
    // The same blow takes more a frame later; the next one of the combo is another.
    r.loses(5);
    r.frames(2);
    assert!(r.hits().is_empty());
    r.frames(20);
    r.g.in_hand = Some(KNIFE);
    r.frame();
    r.loses(40);
    r.frame();
    assert_eq!(r.hits(), [Hit { weapon: KNIFE, damage: 40, ..blow }]);
    assert_eq!(r.g.health[&r.copy()].0, 200);
}

#[test]
fn a_blow_that_knocks_out_is_a_hard_one_and_the_copy_is_made_again_after_the_fight() {
    let mut r = Ring::new();
    r.g.swings = true;
    r.frame();
    r.loses(190);
    r.frame();
    let hits = r.hits();
    assert_eq!((hits.len(), hits[0].damage, hits[0].down), (1, 30, true));
    let first = r.copy();
    r.g.swings = false;
    r.frames(200);
    assert_eq!(r.copy(), first, "not in the middle of it");
    r.frames(100);
    assert_ne!(r.copy(), first);
    assert!(r.g.fair.contains(&r.copy()), "to be fought like the first");
}

#[test]
fn a_shot_hits_who_is_on_its_line_and_is_told_to_all() {
    let mut r = Ring::new();
    r.g.view = Some(([0.0, -2.0, 11.0], [0.0; 3]));
    r.fire();
    let shots: Vec<_> = r.out.iter().filter(|o| matches!(o, Outgoing::Event { event: EVENT_SHOOT, .. })).collect();
    assert_eq!(shots, [&Outgoing::Event { event: EVENT_SHOOT, data: seventh_proto::shot([0.0, 58.0, 11.0]) }]);
    r.loses(34);
    r.frame();
    assert_eq!(r.hits(), [Hit { victim: BETO, weapon: PISTOL, damage: 34, kind: Kind::Shot, down: false }]);
    // Two of a fast weapon count as two.
    r.fire();
    r.loses(34);
    r.fire();
    r.loses(34);
    r.frame();
    assert_eq!(r.hits().len(), 2);
    // From farther than the line is wide, the other way touches nobody, whatever takes the
    // copy's health.
    r.frames(100);
    r.g.coords.insert(r.me, [0.0, -20.0, 10.0]);
    r.g.view = Some(([0.0, -22.0, 11.0], [0.0, 0.0, std::f32::consts::FRAC_PI_2]));
    r.fire();
    r.loses(34);
    r.frame();
    assert!(r.hits().is_empty());
    assert_eq!(r.g.health[&r.copy()].0, 200);
}

#[test]
fn what_the_player_did_not_do_is_given_back_and_not_told() {
    let mut r = Ring::new();
    r.loses(50);
    r.frame();
    assert!(r.hits().is_empty());
    assert_eq!(r.g.health[&r.copy()].0, 200);
    // From a vehicle nobody is punched.
    (r.g.swings, r.g.gait.in_vehicle) = (true, true);
    r.frame();
    r.loses(50);
    r.frame();
    // The dead strike nobody either.
    (r.g.gait.in_vehicle, r.dead) = (false, true);
    r.frame();
    r.loses(50);
    r.frame();
    assert!(r.hits().is_empty());
}

#[test]
fn a_copy_that_dies_here_falls_and_is_made_again_if_its_player_lives() {
    for dies in [false, true] {
        let mut r = Ring::new();
        r.g.view = Some(([0.0, -2.0, 11.0], [0.0; 3]));
        r.fire();
        r.loses(200);
        r.frame();
        assert_eq!(r.hits().first().map(|h| h.damage), Some(200));
        let first = r.copy();
        assert!(!r.peds.get(BETO).unwrap().takes_bones(r.now), "it falls as the game has it");
        r.net.remotes.get_mut(&BETO).unwrap().dead = dies;
        r.frames(200);
        assert_eq!(r.copy() == first, dies);
        assert!(!r.g.log.iter().any(|l| l.starts_with("kill")), "it was dead already");
        assert!(r.hits().is_empty(), "told once");
        r.net.remotes.get_mut(&BETO).unwrap().dead = false;
        r.frames(30);
        assert_ne!(r.copy(), first);
        assert!(r.g.fair.contains(&r.copy()));
    }
}

#[test]
fn the_games_reaction_shows_on_the_copy_for_a_moment() {
    let mut r = Ring::new();
    r.g.swings = true;
    r.frame();
    assert!(r.peds.get(BETO).unwrap().takes_bones(r.now));
    r.loses(20);
    r.frame();
    assert!(!r.peds.get(BETO).unwrap().takes_bones(r.now));
    r.g.log.clear();
    r.frame();
    assert!(r.g.log.is_empty(), "no order in the middle of it: {:?}", r.g.log);
    assert!(r.peds.get(BETO).unwrap().takes_bones(r.now + 200));
}

#[test]
fn a_mate_of_the_group_cannot_be_fought_until_they_leave_it() {
    use seventh_proto::group::{Group, Member, Party};
    let mut r = Ring::new();
    let c = r.copy();
    let of = |net| Member { id: net as i64, name: String::new(), level: 1, net };
    r.net.party = Some(Party { group: Some(Group { members: vec![of(7), of(BETO)], ..Group::default() }), invites: vec![] });
    r.g.swings = true;
    r.frames(20);
    assert!(!r.g.fair.contains(&c));
    r.loses(22);
    r.frames(20);
    assert!(r.hits().is_empty() && r.copy() == c, "told to nobody");
    // The group was dissolved.
    r.net.party = Some(Party::default());
    r.frames(20);
    assert!(r.g.fair.contains(&c));
    r.hits();
    r.loses(22);
    r.frame();
    assert_eq!(r.hits().len(), 1);
}

#[test]
fn a_copy_far_away_or_dead_cannot_be_fought_and_can_again() {
    let mut r = Ring::new();
    let c = r.copy();
    r.g.coords.insert(r.me, [0.0, 500.0, 10.0]);
    r.frame();
    assert!(!r.g.fair.contains(&c), "passive again");
    r.g.coords.insert(r.me, [0.0, 0.0, 10.0]);
    r.frames(10);
    assert!(r.g.fair.contains(&c));
    // Made passive by who shows it after a vehicle that was not here: fought all the same.
    let seat = |car| RemoteInfo { seat: Some(crate::remotes::Seat { car, seat: 0 }), ..info(BETO, false) };
    r.peds.update(&mut r.g, r.now, &[seat(None)]);
    r.f.step(&mut r.g, r.now, &r.net, r.me, false, &mut r.peds, &mut r.passers, &mut r.out);
    r.frame();
    assert!(!r.g.fair.contains(&c));
    r.frames(10);
    assert!(r.g.fair.contains(&c));
}

#[test]
fn a_hit_takes_what_it_says_whatever_the_game_makes_of_it() {
    let mut r = Ring::new();
    r.struck(20, false);
    assert_eq!(r.mine(), 130);
    // The game takes less than it was told to.
    r.g.spares = 6;
    r.struck(20, false);
    assert_eq!(r.mine(), 110);
    // Armour has its part.
    (r.g.spares, r.g.armour) = (0, 15.0);
    r.struck(20, false);
    assert_eq!(r.mine(), 105);
    // It never kills by itself.
    r.struck(250, false);
    assert_eq!(r.mine(), 0);
    let hurts = r.g.log.iter().filter(|l| l.starts_with("hurt")).count();
    r.dead = true;
    r.struck(20, false);
    // Back to life, and safe for a moment.
    r.g.health.insert(r.me, (200, 200));
    r.dead = false;
    r.struck(20, false);
    assert_eq!((r.mine(), r.g.log.iter().filter(|l| l.starts_with("hurt")).count()), (200, hurts));
    r.frames((SAFE_MS / 16 + 1) as usize);
    r.struck(20, false);
    assert_eq!(r.mine(), 180);
}

#[test]
fn hits_from_before_a_loading_are_over() {
    let mut r = Ring::new();
    r.told(Act::Hit(Hit { victim: 7, weapon: UNARMED, damage: 20, kind: Kind::Blow, down: false }));
    r.now += HIT_OLD_MS;
    r.frame();
    assert_eq!(r.mine(), 150);
}

#[test]
fn a_knock_down_ends_by_itself_and_with_the_session() {
    let mut r = Ring::new();
    r.struck(30, true);
    assert!(r.g.lies);
    r.frames(2_500 / 16 + 2);
    assert!(!r.g.lies);
    r.struck(30, true);
    assert!(!r.g.lies, "nobody is kept on the ground");
    r.frames(3_000 / 16 + 2);
    r.struck(30, true);
    assert!(r.g.lies);
    r.f.clear(&mut r.g);
    assert!(!r.g.lies);
}

#[test]
fn what_a_copy_does_by_itself_is_given_back() {
    let mut r = Ring::new();
    let c = r.copy();
    r.g.health.get_mut(&r.me).unwrap().0 = 110;
    r.g.harms.insert((r.me, c));
    r.frame();
    assert_eq!(r.mine(), 150);
    // A fall after a hit is a fall.
    r.struck(20, false);
    r.g.health.get_mut(&r.me).unwrap().0 = 100;
    r.frame();
    assert_eq!(r.mine(), 100);
}

#[test]
fn a_shot_and_a_blow_come_with_the_movement_the_copy_shows() {
    let mut r = Ring::new();
    r.net.weapons.insert(BETO, (PISTOL, true));
    r.peds.lags.insert(BETO, 50);
    r.told(Act::Shot([0.0, 62.0, 10.0]));
    r.struck(20, false);
    r.frames(2);
    assert_eq!((r.g.shots.len(), r.mine()), (0, 150));
    r.frames(2);
    assert_eq!((r.g.shots.len(), r.mine()), (1, 130));
    // Never long, whatever the line does.
    r.peds.lags.insert(BETO, 5_000);
    r.struck(20, false);
    r.frames(17);
    assert_eq!(r.mine(), 110);
    // What is left when one goes is not done.
    r.struck(20, false);
    r.f.clear(&mut r.g);
    r.frames(30);
    assert_eq!(r.mine(), 110);
}

#[test]
fn a_shot_is_shown_from_the_copys_hand_and_harms_nobody() {
    let mut r = Ring::new();
    let c = r.copy();
    r.net.weapons.insert(BETO, (PISTOL, true));
    r.told(Act::Shot([0.0, 62.0, 10.0]));
    r.frame();
    assert_eq!(r.g.shots, [(c, [0.0, 2.7, 10.45], [0.0, 62.0, 10.0], PISTOL)]);
    assert!(r.g.shielded);
    r.frames(2_500 / 16 + 2);
    assert!(!r.g.shielded, "strangers can hurt the player again");
    // A knife fires nothing, nor does a shot from long ago.
    r.net.weapons.insert(BETO, (KNIFE, true));
    r.told(Act::Shot([0.0, 62.0, 10.0]));
    r.frame();
    r.net.weapons.insert(BETO, (PISTOL, true));
    r.told(Act::Shot([0.0, 62.0, 10.0]));
    r.now += SHOT_OLD_MS;
    r.frame();
    assert_eq!(r.g.shots.len(), 1);
    r.told(Act::Shot([0.0, 62.0, 10.0]));
    r.frame();
    r.f.clear(&mut r.g);
    assert!(!r.g.shielded);
}

#[test]
fn a_copy_fires_its_own_weapon_and_a_bullet_makes_up_for_one_that_did_not() {
    for works in [true, false] {
        let mut r = Ring::new();
        r.g.copies_fire = works;
        let copy = r.copy();
        r.g.copies_hold.insert(copy, PISTOL);
        r.net.weapons.insert(BETO, (PISTOL, true));
        for _ in 0..10 {
            r.told(Act::Shot([0.0, 62.0, 10.0]));
            r.frames(8);
        }
        let (fired, bullets) = (r.g.fired.len(), r.g.shots.len());
        // Three as the weapon is, three with rounds in it, then bullets; none is lost.
        assert_eq!((fired, bullets), if works { (10, 0) } else { (6, 10) });
    }
}

#[test]
fn the_passers_by_and_those_not_shown_strike_nobody_here() {
    let mut r = Ring::new();
    // Their number may be anybody's who is not here.
    r.net.fights.lock().unwrap().push_back(Told { from: 9, at: r.now, what: Act::Shot([0.0; 3]) });
    let hit = Hit { victim: 7, weapon: UNARMED, damage: 20, kind: Kind::Blow, down: false };
    r.net.fights.lock().unwrap().push_back(Told { from: 9, at: r.now, what: Act::Hit(hit) });
    // One of the street's beside the player: no one to fight.
    let mut other = view(12, "x");
    other.kind = seventh_proto::ENTITY_PED;
    r.net.remotes.insert(12, other);
    r.passers.set_fallback(7);
    r.frames(30);
    let passer = r.passers.get(12).and_then(|p| p.ped).unwrap();
    assert!(!r.g.fair.contains(&passer));
    assert_eq!((r.mine(), r.g.shots.len()), (150, 0));
}

#[test]
fn health_is_told_when_it_changes_and_a_death_at_once() {
    let mut v = Vital::default();
    assert_eq!(v.tell(1_000, false, None), None, "a game that does not say");
    assert_eq!(v.tell(1_000, false, Some(150)), Some(seventh_proto::health(150, false)));
    assert_eq!((v.tell(1_100, false, Some(130)), v.tell(1_600, false, Some(120))), (None, Some(seventh_proto::health(120, false))));
    assert_eq!(v.tell(1_610, true, Some(0)), Some(seventh_proto::health(0, true)));
    assert_eq!(v.tell(9_000, true, Some(0)), None);
    assert_eq!(v.tell(9_010, false, None), Some(seventh_proto::health(-1, false)));
}

#[test]
fn another_games_guard_is_fought_like_a_player_and_its_shots_are_seen() {
    const GUARD: u16 = 40;
    let mut r = Ring::new();
    r.net.my_id = Some(7);
    let mut it = view(GUARD, "");
    it.kind = ENTITY_PED;
    it.owner = BETO;
    it.model = Some(seventh_proto::Model { model: 7, look: 0 });
    r.net.remotes.insert(GUARD, it);
    r.net.weapons.insert(GUARD, (PISTOL, true));
    r.passers.set_fallback(7);
    r.frames(20);
    let copy = r.passers.get(GUARD).and_then(|p| p.ped).expect("its copy");
    assert!(!r.g.fair.contains(&copy), "not without a reason");
    for _ in 0..20 {
        r.f.foes.insert(GUARD);
        r.frame();
    }
    assert!(r.g.fair.contains(&copy));
    r.g.view = Some(([0.0, 0.0, 10.0], [0.0, 0.0, 0.0]));
    r.f.foes.insert(GUARD);
    r.fire();
    r.g.health.get_mut(&copy).unwrap().0 -= 30;
    r.g.harms.insert((copy, r.me));
    r.f.foes.insert(GUARD);
    r.frame();
    assert!(r.hits().iter().any(|h| h.victim == GUARD && h.damage == 30));
    r.net.fights.lock().unwrap().push_back(Told { from: GUARD, at: r.now, what: Act::Shot([0.0, 0.0, 10.0]) });
    r.frames(3);
    assert!(r.g.shots.iter().any(|s| s.0 == copy && s.3 == PISTOL));
    // What Beto did to a guard of ours is not done to us.
    let had = r.mine();
    r.told(Act::Hit(Hit { victim: 41, weapon: PISTOL, damage: 50, kind: Kind::Shot, down: false }));
    r.frames(3);
    assert_eq!((r.mine(), r.f.on_ours.len(), r.f.on_ours[0].victim), (had, 1, 41));
}
